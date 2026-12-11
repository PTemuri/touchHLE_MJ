/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! The stack protector that code built with `-fstack-protector` checks on
//! returning from a function.

use crate::dyld::{export_c_func, ConstantExports, FunctionExports, HostConstant};
use crate::mem::ConstVoidPtr;
use crate::Environment;

/// The canary written below each protected frame. A fixed value, so that
/// replays stay deterministic; the canary guards against bugs here, not
/// attacks.
const GUARD: u32 = 0x0a0dff00;

fn __stack_chk_fail(_env: &mut Environment) {
    panic!("The app overwrote its stack (__stack_chk_fail)");
}

pub const CONSTANTS: ConstantExports = &[(
    "___stack_chk_guard",
    HostConstant::Custom(|env| -> ConstVoidPtr {
        env.mem.alloc_and_write(GUARD).cast().cast_const()
    }),
)];

pub const FUNCTIONS: FunctionExports = &[export_c_func!(__stack_chk_fail())];
