/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `net/if.h`

use crate::dyld::FunctionExports;
use crate::export_c_func;
use crate::mem::{ConstPtr, Ptr};
use crate::Environment;

// TODO: struct definition
#[allow(non_camel_case_types)]
struct if_nameindex {}

fn if_nameindex(_env: &mut Environment) -> ConstPtr<if_nameindex> {
    // TODO: implement
    Ptr::null()
}

/// The one interface is the Wi-Fi interface, `en0`, which an iPhone has
/// even when it is not connected. Its index is [EN0_INDEX].
pub const EN0_INDEX: u32 = 1;

fn if_nametoindex(env: &mut Environment, name: ConstPtr<u8>) -> u32 {
    let name = env.mem.cstr_at_utf8(name).unwrap_or("");
    let index = if name == "en0" { EN0_INDEX } else { 0 };
    log_dbg!("if_nametoindex({:?}) => {}", name, index);
    index
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(if_nameindex()),
    export_c_func!(if_nametoindex(_)),
];
