// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(unix)]

use jni::{
    JNIEnv,
    objects::{JObject, JString},
    sys::{jint, jstring},
};
use rabbitden_core::fingerprint::fingerprint_reader;
use std::{fs::File, os::fd::BorrowedFd, ptr};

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
) -> jstring {
    if descriptor < 0 {
        return ptr::null_mut();
    }
    // SAFETY: The private Kotlin caller keeps the ParcelFileDescriptor open
    // until this synchronous JNI call returns.
    let borrowed = unsafe { BorrowedFd::borrow_raw(descriptor) };
    let Ok(owned) = borrowed.try_clone_to_owned() else {
        return ptr::null_mut();
    };
    let Ok(result) = fingerprint_reader(File::from(owned), || Ok(())) else {
        return ptr::null_mut();
    };
    env.new_string(format!("{} {}", result.size_bytes, result.sha256))
        .map_or(ptr::null_mut(), JString::into_raw)
}
