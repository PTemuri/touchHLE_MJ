/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `sys/xattr.h`. Apps set extended attributes to keep files out of iCloud
//! backups, which do not exist here, so setting one does nothing.

use crate::dyld::{export_c_func, FunctionExports};
use crate::mem::{ConstPtr, ConstVoidPtr, GuestUSize};
use crate::Environment;

fn setxattr(
    env: &mut Environment,
    path: ConstPtr<u8>,
    name: ConstPtr<u8>,
    _value: ConstVoidPtr,
    _size: GuestUSize,
    _position: u32,
    _options: i32,
) -> i32 {
    log_dbg!(
        "setxattr({:?}, {:?}, …) => 0, ignored",
        env.mem.cstr_at_utf8(path),
        env.mem.cstr_at_utf8(name)
    );
    0
}

pub const FUNCTIONS: FunctionExports = &[export_c_func!(setxattr(_, _, _, _, _, _))];
