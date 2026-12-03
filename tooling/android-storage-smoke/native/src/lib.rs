// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(unix)]

use jni::{
    JNIEnv,
    objects::{JCharArray, JObject, JString, JValue},
    sys::{jboolean, jint, jlong, jstring},
};
use rabbitden_core::{
    Library,
    fingerprint::{LocalFingerprint, fingerprint_copy, fingerprint_reader},
    storage::{DocumentTree, EntryKind},
};
use std::{
    fs::File,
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
        let descriptor = env
            .call_method(&parcel, "getFd", "()I", &[])
            .ok()?
            .i()
            .ok()?;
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
    let requested = if directory == 0 {
        EntryKind::ByteFile
    } else {
        EntryKind::Directory
    };
    select_document(
        &mut env,
        &cursor,
        &display_name,
        &directory_mime,
        requested,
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
    requested: EntryKind,
    unavailable_flags: jint,
) -> jni::errors::Result<Option<JString<'local>>> {
    let mut selected = None;
    while env.call_method(cursor, "moveToNext", "()Z", &[])?.z()? {
        let name = cursor_string(env, cursor, 1)?;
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
        let mime = cursor_string(env, cursor, 2)?;
        let mime = env.auto_local(mime);
        let flags = env
            .call_method(cursor, "getInt", "(I)I", &[JValue::Int(3)])?
            .i()?;
        let kind = if mime.as_raw().is_null() || flags & unavailable_flags != 0 {
            EntryKind::Other
        } else if env
            .call_method(
                directory_mime,
                "equals",
                "(Ljava/lang/Object;)Z",
                &[JValue::Object(&mime)],
            )?
            .z()?
        {
            EntryKind::Directory
        } else {
            EntryKind::ByteFile
        };
        if kind != requested {
            continue;
        }
        let id = JString::from(cursor_string(env, cursor, 0)?);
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
