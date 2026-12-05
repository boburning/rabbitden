use jni::{
    JNIEnv,
    objects::{JCharArray, JObject, JString},
    sys::{jlong, jstring},
};
use rabbitden_core::{AndroidRaHashPageImport, AndroidRaPreparation, Error, Library};
use std::{fs::File, io::Write, os::fd::BorrowedFd, ptr};

/// Check an Android document while its provider descriptor remains open.
///
/// # Safety
/// The Android worker supplies valid JNI arguments and owns the parcel throughout this call.
#[allow(
    unsafe_code,
    reason = "JNI entry point and borrowed Android descriptor"
)]
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_boburning_rabbitden_androidlibrary_AndroidLibraryPlugin_checkNesDocument(
    mut env: JNIEnv<'_>,
    _plugin: JObject<'_>,
    database_path: JString<'_>,
    root_id: JString<'_>,
    document_id: JCharArray<'_>,
    parcel: JObject<'_>,
) -> jstring {
    let result = (|| {
        let (path, root, id, reader) =
            read_document_args(&mut env, &database_path, &root_id, &document_id, &parcel)?;
        let runtime = runtime()?;
        let library = runtime.block_on(Library::open(path)).ok()?;
        let prepared = runtime
            .block_on(library.prepare_android_nes_check(&root, &id, reader))
            .ok()?;
        env.call_method(&parcel, "checkError", "()V", &[]).ok()?;
        let checked = runtime.block_on(prepared.complete()).ok()?;
        env.new_string(serde_json::to_string(&checked).ok()?).ok()
    })();
    result.map_or(ptr::null_mut(), JString::into_raw)
}

/// Verify a retained PSP homebrew package before recording the completed read.
///
/// # Safety
/// The Android worker supplies valid JNI arguments and owns the parcel throughout this call.
#[allow(
    unsafe_code,
    reason = "JNI entry point for a retained Android PSP package"
)]
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_boburning_rabbitden_androidlibrary_AndroidLibraryPlugin_checkPspHomebrewDocument(
    mut env: JNIEnv<'_>,
    _plugin: JObject<'_>,
    database_path: JString<'_>,
    root_id: JString<'_>,
    document_id: JCharArray<'_>,
    inventory_revision: jlong,
    parcel: JObject<'_>,
) -> jstring {
    let result = (|| {
        let (path, root, id, reader) =
            read_document_args(&mut env, &database_path, &root_id, &document_id, &parcel)?;
        let runtime = runtime()?;
        let library = runtime.block_on(Library::open(path)).ok()?;
        let prepared = runtime
            .block_on(library.prepare_android_psp_homebrew_check(
                &root,
                &id,
                inventory_revision,
                reader,
            ))
            .ok()?;
        env.call_method(&parcel, "checkError", "()V", &[]).ok()?;
        let checked = runtime.block_on(prepared.complete()).ok()?;
        env.new_string(serde_json::to_string(&checked).ok()?).ok()
    })();
    result.map_or(ptr::null_mut(), JString::into_raw)
}

/// Import a saved Android document only after its provider has completed the read.
///
/// # Safety
/// The Android worker supplies valid JNI arguments and owns the parcel throughout this call.
#[allow(
    unsafe_code,
    reason = "JNI entry point for a retained Android document"
)]
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_boburning_rabbitden_androidlibrary_AndroidLibraryPlugin_importHashPageDocument(
    mut env: JNIEnv<'_>,
    _plugin: JObject<'_>,
    database_path: JString<'_>,
    root_id: JString<'_>,
    document_id: JCharArray<'_>,
    captured_at: JString<'_>,
    parcel: JObject<'_>,
) -> jstring {
    let result = (|| {
        let (path, root, id, reader) =
            read_document_args(&mut env, &database_path, &root_id, &document_id, &parcel)?;
        let captured_at: String = env.get_string(&captured_at).ok()?.into();
        let runtime = runtime()?;
        let library = runtime.block_on(Library::open(path)).ok()?;
        let prepared = runtime.block_on(library.prepare_android_ra_hash_page(
            &root,
            &id,
            &captured_at,
            reader,
        ));
        let outcome = match prepared {
            Ok(Some(prepared)) => {
                env.call_method(&parcel, "checkError", "()V", &[]).ok()?;
                runtime.block_on(prepared.complete())
            }
            Ok(None) => Ok(AndroidRaHashPageImport::CopyUnavailable),
            Err(error) => Err(error),
        };
        let imported = match outcome {
            Ok(imported) => imported,
            Err(Error::LibraryChanged) => AndroidRaHashPageImport::CopyChanged,
            Err(Error::InvalidRaCapture(reason)) => AndroidRaHashPageImport::Refused {
                reason: reason.into(),
            },
            Err(_) => return None,
        };
        env.new_string(serde_json::to_string(&imported).ok()?).ok()
    })();
    result.map_or(ptr::null_mut(), JString::into_raw)
}

/// Prepare a verified raw NES image in the native worker's private staging file.
///
/// # Safety
/// The Android worker supplies valid JNI arguments and holds both descriptors open.
#[allow(
    unsafe_code,
    reason = "JNI entry point for a retained Android cartridge"
)]
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_boburning_rabbitden_androidlibrary_PreparedCopyExport_stageNesDocument(
    mut env: JNIEnv<'_>,
    _export: JObject<'_>,
    database_path: JString<'_>,
    root_id: JString<'_>,
    document_id: JCharArray<'_>,
    source: JObject<'_>,
    staging: JObject<'_>,
    page_game_id: jlong,
    source_sha256: JString<'_>,
    capture_sha256: JString<'_>,
) -> jstring {
    let result = (|| {
        let (path, root, id, reader) =
            read_document_args(&mut env, &database_path, &root_id, &document_id, &source)?;
        let page_game_id = u32::try_from(page_game_id).ok()?;
        let source_sha256: String = env.get_string(&source_sha256).ok()?.into();
        let capture_sha256: String = env.get_string(&capture_sha256).ok()?.into();
        let runtime = runtime()?;
        let library = runtime.block_on(Library::open(path)).ok()?;
        let identity = runtime
            .block_on(library.android_nes_identity(&root, &id))
            .ok()??;
        let prepared = runtime
            .block_on(library.prepare_android_ra_output(
                &root,
                &id,
                identity.system_id,
                page_game_id,
                reader,
            ))
            .ok()??;
        env.call_method(&source, "checkError", "()V", &[]).ok()?;
        let result = match runtime.block_on(prepared.complete()).ok()? {
            AndroidRaPreparation::Prepared { copy } if copy.source_sha256 != source_sha256 => {
                serde_json::json!({ "state": "copy_changed" })
            }
            AndroidRaPreparation::Prepared { copy }
                if copy.listing.capture_sha256 == capture_sha256 =>
            {
                let mut stage = duplicate_document(&mut env, &staging)?;
                stage.write_all(copy.bytes()).ok()?;
                stage.sync_all().ok()?;
                serde_json::json!({
                    "state": "prepared",
                    "sizeBytes": copy.output_bytes,
                    "sha256": copy.output_sha256,
                })
            }
            AndroidRaPreparation::Prepared { .. }
            | AndroidRaPreparation::ListingUnverified { .. } => {
                serde_json::json!({ "state": "listing_changed" })
            }
            AndroidRaPreparation::CopyRejected { .. } => {
                serde_json::json!({ "state": "copy_changed" })
            }
        };
        env.new_string(result.to_string()).ok()
    })();
    result.map_or(ptr::null_mut(), JString::into_raw)
}

/// Stage one exact checked PSP package after the retained descriptor read succeeds.
///
/// # Safety
/// The Android worker supplies valid JNI arguments and holds both descriptors open.
#[allow(unsafe_code, reason = "JNI entry point for a verified PSP package")]
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_boburning_rabbitden_androidlibrary_PreparedCopyExport_stagePspDocument(
    mut env: JNIEnv<'_>,
    _export: JObject<'_>,
    database_path: JString<'_>,
    root_id: JString<'_>,
    document_id: JCharArray<'_>,
    source: JObject<'_>,
    staging: JObject<'_>,
    inventory_revision: jlong,
    source_sha256: JString<'_>,
) -> jstring {
    let result = (|| {
        let (path, root, id, reader) =
            read_document_args(&mut env, &database_path, &root_id, &document_id, &source)?;
        let source_sha256: String = env.get_string(&source_sha256).ok()?.into();
        let runtime = runtime()?;
        let library = runtime.block_on(Library::open(path)).ok()?;
        let prepared = runtime
            .block_on(library.prepare_android_psp_homebrew_check(
                &root,
                &id,
                inventory_revision,
                reader,
            ))
            .ok()?;
        env.call_method(&source, "checkError", "()V", &[]).ok()?;
        let result = match runtime.block_on(prepared.export_bytes(&source_sha256)) {
            Ok(Some(bytes)) => {
                let mut stage = duplicate_document(&mut env, &staging)?;
                stage.write_all(&bytes).ok()?;
                stage.sync_all().ok()?;
                serde_json::json!({
                    "state": "prepared",
                    "sizeBytes": bytes.len(),
                    "sha256": source_sha256,
                })
            }
            Ok(None) => serde_json::json!({ "state": "copy_unavailable" }),
            Err(Error::LibraryChanged) => serde_json::json!({ "state": "copy_changed" }),
            Err(_) => return None,
        };
        env.new_string(result.to_string()).ok()
    })();
    result.map_or(ptr::null_mut(), JString::into_raw)
}

fn read_document_args(
    env: &mut JNIEnv<'_>,
    database_path: &JString<'_>,
    root_id: &JString<'_>,
    document_id: &JCharArray<'_>,
    parcel: &JObject<'_>,
) -> Option<(String, String, Vec<u16>, File)> {
    let path = env.get_string(database_path).ok()?.into();
    let root = env.get_string(root_id).ok()?.into();
    let length = usize::try_from(env.get_array_length(document_id).ok()?).ok()?;
    let mut id = vec![0; length];
    env.get_char_array_region(document_id, 0, &mut id).ok()?;
    Some((path, root, id, duplicate_document(env, parcel)?))
}

#[allow(
    unsafe_code,
    reason = "duplicate a descriptor held by the Android worker"
)]
fn duplicate_document(env: &mut JNIEnv<'_>, parcel: &JObject<'_>) -> Option<File> {
    let descriptor = env
        .call_method(parcel, "getFd", "()I", &[])
        .ok()?
        .i()
        .ok()?;
    if descriptor < 0 {
        return None;
    }
    // SAFETY: the JNI callers hold the Android worker's parcel open until return.
    let descriptor = unsafe { BorrowedFd::borrow_raw(descriptor) };
    Some(File::from(descriptor.try_clone_to_owned().ok()?))
}

fn runtime() -> Option<tokio::runtime::Runtime> {
    tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .ok()
}
