/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Functions the Android library screen calls through JNI.
//!
//! That screen runs in a process of its own in which SDL is never started, so
//! nothing reachable from here may log or use [crate::paths].

use crate::bundle::{Bundle, BundleSummary};
use crate::frameworks::game_kit::score_service::{Client, Forgotten};
use crate::fs::BundleData;
use jni_sys::{jbyte, jbyteArray, jclass, jsize, JNIEnv};
use std::path::{Path, PathBuf};

fn single_line(text: &str) -> String {
    text.replace(['\n', '\r'], " ")
}

/// The reply is a line saying `OK` or `ERROR`. After `ERROR` comes a message.
/// After `OK` come four lines (display name, version, bundle identifier,
/// sandbox directory name) and then the icon as a PNG file, which may be
/// empty.
fn summary_reply(path: &[u8]) -> Vec<u8> {
    let summary = std::panic::catch_unwind(|| {
        let path = std::str::from_utf8(path).map_err(|e| e.to_string())?;
        Bundle::summary_from_host_path(BundleData::open_any(Path::new(path))?)
    })
    .unwrap_or_else(|_| Err("touchHLE could not read this app".to_string()));
    match summary {
        Ok(BundleSummary {
            display_name,
            version,
            identifier,
            sandbox_name,
            icon_png,
        }) => {
            let mut reply = format!(
                "OK\n{}\n{}\n{}\n{}\n",
                single_line(&display_name),
                single_line(&version),
                single_line(&identifier),
                single_line(&sandbox_name),
            )
            .into_bytes();
            reply.extend(icon_png.unwrap_or_default());
            reply
        }
        Err(message) => format!("ERROR\n{}", single_line(&message)).into_bytes(),
    }
}

/// The reply is `OK` and then `FORGOTTEN`, `UNKNOWN` (the server no longer
/// knew this install) or `NOT_REGISTERED`, each on a line; or `ERROR` and a
/// message.
fn forget_reply(server: &[u8], directory: &[u8]) -> Vec<u8> {
    let outcome = std::panic::catch_unwind(|| {
        let server = std::str::from_utf8(server).map_err(|e| e.to_string())?;
        let directory = std::str::from_utf8(directory).map_err(|e| e.to_string())?;
        Client::new(server, "", "", "", PathBuf::from(directory))?.forget()
    })
    .unwrap_or_else(|_| Err("touchHLE could not send the request".to_string()));
    match outcome {
        Ok(Forgotten::Deleted) => b"OK\nFORGOTTEN".to_vec(),
        Ok(Forgotten::AlreadyUnknown) => b"OK\nUNKNOWN".to_vec(),
        Ok(Forgotten::NotRegistered) => b"OK\nNOT_REGISTERED".to_vec(),
        Err(message) => format!("ERROR\n{}", single_line(&message)).into_bytes(),
    }
}

unsafe fn read_byte_array(env: *mut JNIEnv, array: jbyteArray) -> Vec<u8> {
    let functions = (**env).v1_1;
    let len = (functions.GetArrayLength)(env, array);
    let mut bytes = vec![0u8; len as usize];
    (functions.GetByteArrayRegion)(env, array, 0, len, bytes.as_mut_ptr() as *mut jbyte);
    bytes
}

unsafe fn new_byte_array(env: *mut JNIEnv, bytes: &[u8]) -> jbyteArray {
    let functions = (**env).v1_1;
    let array = (functions.NewByteArray)(env, bytes.len() as jsize);
    if !array.is_null() {
        (functions.SetByteArrayRegion)(
            env,
            array,
            0,
            bytes.len() as jsize,
            bytes.as_ptr() as *const jbyte,
        );
    }
    array
}

/// `static native byte[] nativeForget(byte[] server, byte[] directory)` of
/// `org.touchhle.android.ScoreServer`: ask the score server to forget this
/// install. `directory` is where `touchHLE_scores.json` is kept. Blocks until
/// the server replies.
///
/// # Safety
///
/// To be called by the Java virtual machine only.
#[no_mangle]
pub unsafe extern "system" fn Java_org_touchhle_android_ScoreServer_nativeForget(
    env: *mut JNIEnv,
    _class: jclass,
    server: jbyteArray,
    directory: jbyteArray,
) -> jbyteArray {
    let server = read_byte_array(env, server);
    let directory = read_byte_array(env, directory);
    new_byte_array(env, &forget_reply(&server, &directory))
}

/// `static native byte[] nativeText()` of `org.touchhle.android.Licences`:
/// what `--copyright` prints, without the licences of the bundled libraries
/// and fonts.
///
/// # Safety
///
/// To be called by the Java virtual machine only.
#[no_mangle]
pub unsafe extern "system" fn Java_org_touchhle_android_Licences_nativeText(
    env: *mut JNIEnv,
    _class: jclass,
) -> jbyteArray {
    new_byte_array(
        env,
        crate::licenses::get_text_without_bundled_files().as_bytes(),
    )
}

/// `static native byte[] nativeSummary(byte[] path)` of
/// `org.touchhle.android.AppBundle`.
///
/// # Safety
///
/// To be called by the Java virtual machine only.
#[no_mangle]
pub unsafe extern "system" fn Java_org_touchhle_android_AppBundle_nativeSummary(
    env: *mut JNIEnv,
    _class: jclass,
    path: jbyteArray,
) -> jbyteArray {
    let path = read_byte_array(env, path);
    new_byte_array(env, &summary_reply(&path))
}
