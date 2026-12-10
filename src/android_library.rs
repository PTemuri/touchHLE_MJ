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
use crate::fs::BundleData;
use jni_sys::{jbyte, jbyteArray, jclass, jsize, JNIEnv};
use std::path::Path;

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
    let functions = (**env).v1_1;
    let path_len = (functions.GetArrayLength)(env, path);
    let mut path_bytes = vec![0u8; path_len as usize];
    (functions.GetByteArrayRegion)(
        env,
        path,
        0,
        path_len,
        path_bytes.as_mut_ptr() as *mut jbyte,
    );

    let reply = summary_reply(&path_bytes);

    let reply_array = (functions.NewByteArray)(env, reply.len() as jsize);
    if !reply_array.is_null() {
        (functions.SetByteArrayRegion)(
            env,
            reply_array,
            0,
            reply.len() as jsize,
            reply.as_ptr() as *const jbyte,
        );
    }
    reply_array
}
