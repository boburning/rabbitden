use jni::{
    JNIEnv,
    objects::{JCharArray, JObject, JString},
    sys::jstring,
};
use rabbitden_core::Library;
use std::{fs::File, os::fd::BorrowedFd, ptr};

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
        let path: String = env.get_string(&database_path).ok()?.into();
        let root: String = env.get_string(&root_id).ok()?.into();
        let length = usize::try_from(env.get_array_length(&document_id).ok()?).ok()?;
        let mut id = vec![0; length];
        env.get_char_array_region(&document_id, 0, &mut id).ok()?;
        let descriptor = env
            .call_method(&parcel, "getFd", "()I", &[])
            .ok()?
            .i()
            .ok()?;
        if descriptor < 0 {
            return None;
        }
        // SAFETY: the Android worker holds the parcel open until this call returns.
        let descriptor = unsafe { BorrowedFd::borrow_raw(descriptor) };
        let reader = File::from(descriptor.try_clone_to_owned().ok()?);
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .ok()?;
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
