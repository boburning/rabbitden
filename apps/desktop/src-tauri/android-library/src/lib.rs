//! Read Android document trees through the platform's retained grants.
#![cfg(unix)]

use jni::{
    JNIEnv,
    objects::{JObject, JString},
};
use rabbitden_core::{AndroidInventoryFile, Error, Library, Result};
use std::path::Path;

#[cfg(all(target_os = "android", feature = "shell"))]
mod identify;
#[cfg(all(target_os = "android", feature = "shell"))]
mod mobile;
#[cfg(all(target_os = "android", feature = "shell"))]
mod publish;
#[cfg(all(target_os = "android", feature = "shell"))]
pub use mobile::{AndroidLibrary, NesExportRequest, PickedFolder, VerifiedPspRequest, init};

/// Publish a complete walk supplied by an Android provider cursor.
pub async fn publish_inventory(
    library: &Library,
    root_id: &str,
    cache: &Path,
    env: &mut JNIEnv<'_>,
    cursor: &JObject<'_>,
) -> Result<u64> {
    library
        .publish_android_inventory(
            root_id,
            cache,
            std::iter::from_fn(|| inventory_file(env, cursor)),
        )
        .await
}

fn inventory_file(
    env: &mut JNIEnv<'_>,
    cursor: &JObject<'_>,
) -> Option<Result<AndroidInventoryFile>> {
    match next_inventory_file(env, cursor) {
        Ok(Some(json)) => Some(serde_json::from_str(&json).map_err(Error::from)),
        Ok(None) => None,
        Err(_) => Some(Err(Error::InvalidStoredValue(
            "The Android provider listing did not finish".into(),
        ))),
    }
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
