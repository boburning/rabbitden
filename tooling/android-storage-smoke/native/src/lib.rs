// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(unix)]

use jni::{
    JNIEnv,
    objects::{JCharArray, JObject, JString, JValue},
    sys::{jboolean, jint, jlong, jstring},
};
use rabbitden_core::{
    AndroidRaPreparation, Error, Library,
    fingerprint::{LocalFingerprint, fingerprint_copy, fingerprint_reader},
    storage::{DocumentTree, StorageEntry},
};
use std::{
    fs::File,
    io::Write,
    os::{fd::BorrowedFd, unix::fs::MetadataExt},
    ptr,
};

/// Register the identity of a provider tree in the core's private workspace.
///
/// # Safety
/// The JVM must supply valid JNI arguments. The caller checks the retained grant.
#[allow(
    unsafe_code,
    reason = "JNI symbol export for the private smoke database"
)]
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_boburning_rabbitden_storagesmoke_StorageSmokeActivity_registerDocumentTree(
    mut env: JNIEnv<'_>,
    _activity: JObject<'_>,
    database_path: JString<'_>,
    provider_authority: JString<'_>,
    document_id: JCharArray<'_>,
) -> jstring {
    let registered = (|| {
        let path: String = env.get_string(&database_path).ok()?.into();
        let authority: String = env.get_string(&provider_authority).ok()?.into();
        let id = document_id_units(&env, &document_id)?;
        let tree = DocumentTree::new(&authority, &id)?;
        storage_runtime()?.block_on(async {
            let library = Library::open(path).await.ok()?;
            library.register_android_tree(&tree).await.ok()
        })
    })();
    registered
        .and_then(|root| env.new_string(root).ok())
        .map_or(ptr::null_mut(), JString::into_raw)
}

/// Read a retained tree's listing through the Android provider cursor.
///
/// # Safety
/// The JVM supplies valid JNI arguments and keeps the cursor open for the call.
#[allow(
    unsafe_code,
    reason = "JNI symbol export for the provider inventory cursor"
)]
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_boburning_rabbitden_storagesmoke_StorageSmokeActivity_publishInventory(
    mut env: JNIEnv<'_>,
    _activity: JObject<'_>,
    database_path: JString<'_>,
    root_id: JString<'_>,
    cache_directory: JString<'_>,
    cursor: JObject<'_>,
) -> jboolean {
    let published = (|| {
        let path: String = env.get_string(&database_path).ok()?.into();
        let root_id: String = env.get_string(&root_id).ok()?.into();
        let cache: String = env.get_string(&cache_directory).ok()?.into();
        let runtime = storage_runtime()?;
        let library = runtime.block_on(Library::open(path)).ok()?;
        let files = std::iter::from_fn(|| match next_inventory_file(&mut env, &cursor) {
            Ok(Some(json)) => Some(serde_json::from_str(&json).map_err(Error::from)),
            Ok(None) => None,
            Err(_) => Some(Err(Error::InvalidStoredValue(
                "The Android provider listing did not finish".into(),
            ))),
        });
        runtime
            .block_on(library.publish_android_inventory(&root_id, cache.as_ref(), files))
            .ok()
    })();
    jboolean::from(published.is_some())
}

fn next_inventory_file(
    env: &mut JNIEnv<'_>,
    cursor: &JObject<'_>,
) -> jni::errors::Result<Option<String>> {
    env.with_local_frame(4, |env| {
        let value = env
            .call_method(cursor, "nextFile", "()Ljava/lang/String;", &[])?
            .l()?;
        if value.is_null() {
            return Ok(None);
        }
        Ok(Some(env.get_string(&JString::from(value))?.into()))
    })
}

/// Record the byte observation only after Android confirms the read.
///
/// # Safety
/// The JVM must supply valid arguments and keep the parcel descriptor open.
#[allow(unsafe_code, reason = "JNI export and a borrowed Android descriptor")]
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_boburning_rabbitden_storagesmoke_StorageSmokeActivity_observeDocument(
    mut env: JNIEnv<'_>,
    _activity: JObject<'_>,
    database_path: JString<'_>,
    root_id: JString<'_>,
    document_id: JCharArray<'_>,
    parcel: JObject<'_>,
    declared_size: jlong,
) -> jstring {
    let result = (|| {
        let path: String = env.get_string(&database_path).ok()?.into();
        let root_id: String = env.get_string(&root_id).ok()?.into();
        let id = document_id_units(&env, &document_id)?;
        let descriptor = parcel_descriptor(&mut env, &parcel)?;
        // SAFETY: the Kotlin caller owns this parcel throughout the call.
        let file = unsafe { duplicate(descriptor) }?;
        let fingerprint = fingerprint_file(file, declared_size)?;
        env.call_method(&parcel, "checkError", "()V", &[]).ok()?;
        storage_runtime()?.block_on(async {
            let library = Library::open(path).await.ok()?;
            library
                .record_android_document(&root_id, &id, &fingerprint)
                .await
                .ok()
        })?;
        Some(fingerprint)
    })();
    java_fingerprint(&env, result)
}

/// Save an approved check from a fresh provider descriptor.
///
/// # Safety
/// The JVM must supply valid arguments and keep the parcel descriptor open.
#[allow(unsafe_code, reason = "JNI export and a borrowed Android descriptor")]
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_boburning_rabbitden_storagesmoke_StorageSmokeActivity_identifyDocument(
    mut env: JNIEnv<'_>,
    _activity: JObject<'_>,
    database_path: JString<'_>,
    root_id: JString<'_>,
    document_id: JCharArray<'_>,
    parcel: JObject<'_>,
    system_id: jint,
) -> jstring {
    let result = (|| {
        let path: String = env.get_string(&database_path).ok()?.into();
        let root_id: String = env.get_string(&root_id).ok()?.into();
        let id = document_id_units(&env, &document_id)?;
        let system_id = u32::try_from(system_id).ok()?;
        let descriptor = parcel_descriptor(&mut env, &parcel)?;
        // SAFETY: the Kotlin caller owns this parcel throughout the call.
        let file = unsafe { duplicate(descriptor) }?;
        let runtime = storage_runtime()?;
        let library = runtime.block_on(Library::open(path)).ok()?;
        let prepared = runtime
            .block_on(library.prepare_android_ra_check(&root_id, &id, system_id, file))
            .ok()
            .flatten()?;
        env.call_method(&parcel, "checkError", "()V", &[]).ok()?;
        let checked = runtime.block_on(prepared.complete()).ok()?;
        let json = serde_json::to_string(&checked).ok()?;
        env.new_string(json).ok()
    })();
    result.map_or(ptr::null_mut(), JString::into_raw)
}

fn parcel_descriptor(env: &mut JNIEnv<'_>, parcel: &JObject<'_>) -> Option<jint> {
    env.call_method(parcel, "getFd", "()I", &[]).ok()?.i().ok()
}

/// Prepare reviewed cartridge bytes in an app-private scratch file.
///
/// # Safety
/// The JVM must supply valid arguments and keep both parcel descriptors open.
#[allow(unsafe_code, reason = "JNI export and borrowed Android descriptors")]
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_boburning_rabbitden_storagesmoke_StorageSmokeActivity_prepareDocument(
    mut env: JNIEnv<'_>,
    _activity: JObject<'_>,
    database_path: JString<'_>,
    capture_path: JString<'_>,
    root_id: JString<'_>,
    document_id: JCharArray<'_>,
    parcel: JObject<'_>,
    staging_descriptor: jint,
    system_id: jint,
    page_game_id: jint,
) -> jstring {
    let result = (|| {
        let path: String = env.get_string(&database_path).ok()?.into();
        let capture_path: String = env.get_string(&capture_path).ok()?.into();
        let root_id: String = env.get_string(&root_id).ok()?.into();
        let id = document_id_units(&env, &document_id)?;
        let system_id = u32::try_from(system_id).ok()?;
        let page_game_id = u32::try_from(page_game_id).ok()?;
        let descriptor = parcel_descriptor(&mut env, &parcel)?;
        // SAFETY: the Kotlin caller owns both descriptors throughout the call.
        let input = unsafe { duplicate(descriptor) }?;
        let mut staging = unsafe { duplicate(staging_descriptor) }?;
        let runtime = storage_runtime()?;
        let library = runtime.block_on(Library::open(path)).ok()?;
        if std::path::Path::new(&capture_path).is_file() {
            runtime
                .block_on(library.import_ra_capture(capture_path))
                .ok()?;
        }
        let prepared = runtime
            .block_on(library.prepare_android_ra_output(
                &root_id,
                &id,
                system_id,
                page_game_id,
                input,
            ))
            .ok()
            .flatten()?;
        env.call_method(&parcel, "checkError", "()V", &[]).ok()?;
        let result = runtime.block_on(prepared.complete()).ok()?;
        if let AndroidRaPreparation::Prepared { copy } = &result {
            staging.write_all(copy.bytes()).ok()?;
            staging.sync_all().ok()?;
        }
        let json = serde_json::to_string(&result).ok()?;
        env.new_string(json).ok()
    })();
    result.map_or(ptr::null_mut(), JString::into_raw)
}

fn document_id_units(env: &JNIEnv<'_>, document_id: &JCharArray<'_>) -> Option<Vec<u16>> {
    let length = usize::try_from(env.get_array_length(document_id).ok()?).ok()?;
    let mut id = vec![0; length];
    env.get_char_array_region(document_id, 0, &mut id).ok()?;
    Some(id)
}

fn storage_runtime() -> Option<tokio::runtime::Runtime> {
    tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .ok()
}

/// Select a unique child from the provider cursor. Keep document IDs opaque.
///
/// # Safety
/// The JVM must supply valid JNI arguments and keep the cursor open for this call.
#[allow(
    unsafe_code,
    reason = "JNI symbol export for the private provider cursor"
)]
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_boburning_rabbitden_storagesmoke_StorageSmokeActivity_findDocument(
    mut env: JNIEnv<'_>,
    _activity: JObject<'_>,
    cursor: JObject<'_>,
    display_name: JString<'_>,
    directory_mime: JString<'_>,
    directory: jboolean,
    unavailable_flags: jint,
) -> jstring {
    select_document(
        &mut env,
        &cursor,
        &display_name,
        &directory_mime,
        directory != 0,
        unavailable_flags,
    )
    .ok()
    .flatten()
    .map_or(ptr::null_mut(), JString::into_raw)
}

fn select_document<'local>(
    env: &mut JNIEnv<'local>,
    cursor: &JObject<'_>,
    expected_name: &JString<'_>,
    directory_mime: &JString<'_>,
    directory: bool,
    unavailable_flags: jint,
) -> jni::errors::Result<Option<JString<'local>>> {
    let mut selected = None;
    while env.call_method(cursor, "moveToNext", "()Z", &[])?.z()? {
        let name = cursor_string(env, cursor, 4)?;
        let name = env.auto_local(name);
        if name.as_raw().is_null()
            || !env
                .call_method(
                    expected_name,
                    "equals",
                    "(Ljava/lang/Object;)Z",
                    &[JValue::Object(&name)],
                )?
                .z()?
        {
            continue;
        }
        let entry = provider_entry(env, cursor, directory_mime, unavailable_flags, 0)?;
        if !matches!(
            (directory, entry),
            (true, StorageEntry::Directory { .. }) | (false, StorageEntry::ByteFile { .. })
        ) {
            continue;
        }
        let id = JString::from(cursor_string(env, cursor, 3)?);
        if selected.is_some()
            || id.as_raw().is_null()
            || env.call_method(&id, "isEmpty", "()Z", &[])?.z()?
        {
            return Ok(None);
        }
        // Return the provider's Java String without decoding or normalizing it.
        selected = Some(id);
    }
    Ok(selected)
}

/// Check the selected document's provider metadata before Kotlin opens its byte stream.
/// # Safety
/// The JVM must supply valid JNI arguments and keep the positioned cursor open.
#[allow(unsafe_code, reason = "JNI export for the private provider cursor")]
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_boburning_rabbitden_storagesmoke_StorageSmokeActivity_readByteDocumentSize(
    mut env: JNIEnv<'_>,
    _activity: JObject<'_>,
    cursor: JObject<'_>,
    directory_mime: JString<'_>,
    unavailable_flags: jint,
) -> jlong {
    match provider_entry(&mut env, &cursor, &directory_mime, unavailable_flags, 0) {
        Ok(StorageEntry::ByteFile { declared_size }) => {
            declared_size.map_or(-1, |size| size as jlong)
        }
        _ => -2,
    }
}

/// Check whether a provider directory advertises file creation.
/// # Safety
/// The JVM must supply valid JNI arguments and keep the positioned cursor open.
#[allow(unsafe_code, reason = "JNI export for the private provider cursor")]
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_boburning_rabbitden_storagesmoke_StorageSmokeActivity_canCreateFiles(
    mut env: JNIEnv<'_>,
    _activity: JObject<'_>,
    cursor: JObject<'_>,
    directory_mime: JString<'_>,
    unavailable_flags: jint,
    create_flag: jint,
) -> jboolean {
    matches!(
        provider_entry(
            &mut env,
            &cursor,
            &directory_mime,
            unavailable_flags,
            create_flag
        ),
        Ok(StorageEntry::Directory {
            can_create_file: true
        })
    )
    .into()
}

// Kotlin uses the same first three columns for a tree cursor and a single document.
fn provider_entry(
    env: &mut JNIEnv<'_>,
    cursor: &JObject<'_>,
    directory_mime: &JString<'_>,
    unavailable_flags: jint,
    create_flag: jint,
) -> jni::errors::Result<StorageEntry> {
    let mime = cursor_string(env, cursor, 0)?;
    let mime = env.auto_local(mime);
    if mime.as_raw().is_null() || cursor_is_null(env, cursor, 1)? {
        return Ok(StorageEntry::Other);
    }
    let flags = env
        .call_method(cursor, "getInt", "(I)I", &[JValue::Int(1)])?
        .i()?;
    let directory = env
        .call_method(
            directory_mime,
            "equals",
            "(Ljava/lang/Object;)Z",
            &[JValue::Object(&mime)],
        )?
        .z()?;
    let size = if directory || cursor_is_null(env, cursor, 2)? {
        None
    } else {
        Some(
            env.call_method(cursor, "getLong", "(I)J", &[JValue::Int(2)])?
                .j()?,
        )
    };
    Ok(classify_entry(
        directory,
        flags & unavailable_flags != 0,
        flags & create_flag != 0,
        size,
    ))
}

fn classify_entry(
    directory: bool,
    unavailable: bool,
    creates_files: bool,
    size: Option<jlong>,
) -> StorageEntry {
    if unavailable {
        StorageEntry::Other
    } else if directory {
        StorageEntry::Directory {
            can_create_file: creates_files,
        }
    } else if let Some(size) = size {
        match u64::try_from(size) {
            Ok(size) => StorageEntry::ByteFile {
                declared_size: Some(size),
            },
            Err(_) => StorageEntry::Other,
        }
    } else {
        StorageEntry::ByteFile {
            declared_size: None,
        }
    }
}

fn cursor_is_null(
    env: &mut JNIEnv<'_>,
    cursor: &JObject<'_>,
    column: jint,
) -> jni::errors::Result<bool> {
    env.call_method(cursor, "isNull", "(I)Z", &[JValue::Int(column)])?
        .z()
}

fn cursor_string<'local>(
    env: &mut JNIEnv<'local>,
    cursor: &JObject<'_>,
    column: jint,
) -> jni::errors::Result<JObject<'local>> {
    env.call_method(
        cursor,
        "getString",
        "(I)Ljava/lang/String;",
        &[JValue::Int(column)],
    )?
    .l()
}

/// Reads a document while the smoke Activity keeps its descriptor open.
///
/// # Safety
/// The JVM must supply valid JNI arguments. A nonnegative descriptor must stay
/// open for this call.
#[allow(
    unsafe_code,
    reason = "JNI symbol export and ownership of an Android file descriptor"
)]
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_boburning_rabbitden_storagesmoke_StorageSmokeActivity_fingerprint(
    env: JNIEnv<'_>,
    _activity: JObject<'_>,
    descriptor: jint,
    declared_size: jlong,
) -> jstring {
    // SAFETY: The private Kotlin caller keeps the descriptor open for the call.
    let result =
        unsafe { duplicate(descriptor) }.and_then(|file| fingerprint_file(file, declared_size));
    java_fingerprint(&env, result)
}

fn fingerprint_file(file: File, declared_size: jlong) -> Option<LocalFingerprint> {
    let expected_size = match declared_size {
        -1 => None,
        size if size >= 0 => Some(size as u64),
        _ => return None,
    };
    fingerprint_reader(file, expected_size, || Ok(())).ok()
}

/// Copies between two local files whose handles remain open in the Activity.
/// # Safety
/// The JVM must supply valid JNI arguments. Both descriptors stay open for this call.
#[allow(
    unsafe_code,
    reason = "JNI export and borrowed file descriptor handoff"
)]
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_boburning_rabbitden_storagesmoke_StorageSmokeActivity_copyBytes(
    env: JNIEnv<'_>,
    _activity: JObject<'_>,
    source: jint,
    output: jint,
    reviewed_size: jlong,
) -> jstring {
    let result = (|| {
        let expected_size = u64::try_from(reviewed_size).ok()?;
        // SAFETY: The two private Kotlin handles are open during this call.
        let input = unsafe { duplicate(source) }?;
        let mut destination = unsafe { duplicate(output) }?;
        let input_metadata = input.metadata().ok()?;
        let destination_metadata = destination.metadata().ok()?;
        if !input_metadata.is_file()
            || !destination_metadata.is_file()
            || destination_metadata.len() != 0
            || (input_metadata.dev(), input_metadata.ino())
                == (destination_metadata.dev(), destination_metadata.ino())
        {
            return None;
        }
        let fingerprint =
            fingerprint_copy(input, &mut destination, expected_size, || Ok(())).ok()?;
        destination.sync_all().ok()?;
        Some(fingerprint)
    })();
    java_fingerprint(&env, result)
}

#[allow(
    unsafe_code,
    reason = "Clone the descriptor without taking ownership of the Android handle"
)]
unsafe fn duplicate(descriptor: jint) -> Option<File> {
    if descriptor < 0 {
        return None;
    }
    // SAFETY: The private JNI callers keep the original descriptor alive.
    let borrowed = unsafe { BorrowedFd::borrow_raw(descriptor) };
    borrowed.try_clone_to_owned().ok().map(File::from)
}

fn java_fingerprint(env: &JNIEnv<'_>, result: Option<LocalFingerprint>) -> jstring {
    result
        .and_then(|fingerprint| {
            env.new_string(format!("{} {}", fingerprint.size_bytes, fingerprint.sha256))
                .ok()
        })
        .map_or(ptr::null_mut(), JString::into_raw)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_metadata_keeps_byte_access_and_output_creation_distinct() {
        assert_eq!(
            classify_entry(true, false, false, None),
            StorageEntry::Directory {
                can_create_file: false
            }
        );
        assert_eq!(
            classify_entry(true, false, true, None),
            StorageEntry::Directory {
                can_create_file: true
            }
        );
        assert_eq!(
            classify_entry(false, false, true, None),
            StorageEntry::ByteFile {
                declared_size: None
            }
        );
        assert_eq!(
            classify_entry(false, false, false, Some(0)),
            StorageEntry::ByteFile {
                declared_size: Some(0)
            }
        );
        for directory in [false, true] {
            assert_eq!(
                classify_entry(directory, true, true, Some(0)),
                StorageEntry::Other
            );
        }
        assert_eq!(
            classify_entry(false, false, false, Some(-1)),
            StorageEntry::Other
        );
    }
}
