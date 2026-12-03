// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(unix)]

use jni::{
    JNIEnv,
    objects::{JObject, JString},
    sys::{jint, jstring},
};
use rabbitden_core::fingerprint::fingerprint_reader;
use std::{fs::File, os::fd::FromRawFd, ptr};

/// Takes ownership of a duplicated, detached descriptor from the smoke Activity.
///
/// # Safety
/// The JVM must supply valid JNI arguments. A nonnegative descriptor must be
/// open and transferred to this call exactly once.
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
    // SAFETY: Kotlin detaches a fresh duplicate exactly once and transfers it
    // in this private call. File closes it on every normal or error return.
    let file = unsafe { File::from_raw_fd(descriptor) };
    let Ok(result) = fingerprint_reader(file, || Ok(())) else {
        return ptr::null_mut();
    };
    env.new_string(format!("{} {}", result.size_bytes, result.sha256))
        .map_or(ptr::null_mut(), JString::into_raw)
}
