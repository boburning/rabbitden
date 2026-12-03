// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(unix)]

use jni::{
    JNIEnv,
    objects::{JObject, JString},
    sys::{jint, jlong, jstring},
};
use rabbitden_core::fingerprint::{LocalFingerprint, fingerprint_copy, fingerprint_reader};
use std::{
    fs::File,
    os::{fd::BorrowedFd, unix::fs::MetadataExt},
    ptr,
};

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
    let expected_size = match declared_size {
        -1 => None,
        size if size >= 0 => Some(size as u64),
        _ => return ptr::null_mut(),
    };
    // SAFETY: The private Kotlin caller keeps the descriptor open for the call.
    let result = unsafe { duplicate(descriptor) }
        .and_then(|file| fingerprint_reader(file, expected_size, || Ok(())).ok());
    java_fingerprint(&env, result)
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
