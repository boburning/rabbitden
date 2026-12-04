use jni::{
    JNIEnv,
    objects::{JCharArray, JObject, JString},
    sys::jstring,
};
use rabbitden_core::{Library, storage::DocumentTree};
use std::ptr;

/// Register and list a tree while the Android worker holds its retained grant.
///
/// # Safety
/// Android supplies valid arguments and keeps the provider cursor open until this call returns.
#[allow(
    unsafe_code,
    reason = "JNI entry point for the Android tree picker worker"
)]
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_boburning_rabbitden_androidlibrary_FolderPickerActivity_publishTree(
    mut env: JNIEnv<'_>,
    _activity: JObject<'_>,
    database_path: JString<'_>,
    cache_path: JString<'_>,
    authority: JString<'_>,
    document_id: JCharArray<'_>,
    name: JString<'_>,
    cursor: JObject<'_>,
) -> jstring {
    let published = (|| {
        let path: String = env.get_string(&database_path).ok()?.into();
        let cache: String = env.get_string(&cache_path).ok()?.into();
        let authority: String = env.get_string(&authority).ok()?.into();
        let name = if name.is_null() {
            None
        } else {
            Some(String::from(env.get_string(&name).ok()?))
        };
        let length = usize::try_from(env.get_array_length(&document_id).ok()?).ok()?;
        let mut id = vec![0; length];
        env.get_char_array_region(&document_id, 0, &mut id).ok()?;
        let tree = DocumentTree::new(&authority, &id)?;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .ok()?;
        runtime.block_on(async {
            let library = Library::open(path).await.ok()?;
            let root = library
                .register_android_tree(&tree, name.as_deref())
                .await
                .ok()?;
            crate::publish_inventory(&library, &root, cache.as_ref(), &mut env, &cursor)
                .await
                .ok()?;
            Some(root)
        })
    })();
    published
        .and_then(|root| env.new_string(root).ok())
        .map_or(ptr::null_mut(), JString::into_raw)
}
