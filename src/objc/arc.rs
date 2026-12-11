/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! The functions that code built with Automatic Reference Counting calls in
//! place of `retain`, `release` and `autorelease` messages.
//!
//! The "return value" variants let Apple's runtime skip an autorelease and the
//! retain that follows it; here they do the plain operations, which has the
//! same effect.

use super::{autorelease, id, msg_class, release, retain, SEL};
use crate::dyld::{export_c_func, FunctionExports};
use crate::mem::{ConstPtr, MutPtr, MutVoidPtr};
use crate::Environment;

fn objc_retain(env: &mut Environment, object: id) -> id {
    retain(env, object)
}

fn objc_release(env: &mut Environment, object: id) {
    release(env, object)
}

fn objc_autorelease(env: &mut Environment, object: id) -> id {
    autorelease(env, object)
}

fn objc_retainAutorelease(env: &mut Environment, object: id) -> id {
    let object = retain(env, object);
    autorelease(env, object)
}

fn objc_autoreleaseReturnValue(env: &mut Environment, object: id) -> id {
    autorelease(env, object)
}

fn objc_retainAutoreleaseReturnValue(env: &mut Environment, object: id) -> id {
    objc_retainAutorelease(env, object)
}

fn objc_retainAutoreleasedReturnValue(env: &mut Environment, object: id) -> id {
    retain(env, object)
}

fn objc_retainBlock(env: &mut Environment, block: MutVoidPtr) -> MutVoidPtr {
    crate::libc::blocks::_Block_copy(env, block)
}

fn objc_storeStrong(env: &mut Environment, location: MutPtr<id>, object: id) {
    let old = env.mem.read(location);
    if old == object {
        return;
    }
    let object = retain(env, object);
    env.mem.write(location, object);
    release(env, old);
}

/// `@autoreleasepool` blocks push a pool and pop it again. The pool object
/// stands for the token.
fn objc_autoreleasePoolPush(env: &mut Environment) -> id {
    msg_class![env; NSAutoreleasePool new]
}

fn objc_autoreleasePoolPop(env: &mut Environment, pool: id) {
    release(env, pool);
}

fn sel_getUid(env: &mut Environment, name: ConstPtr<u8>) -> SEL {
    super::selectors::sel_registerName(env, name)
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(objc_autoreleasePoolPush()),
    export_c_func!(objc_autoreleasePoolPop(_)),
    export_c_func!(sel_getUid(_)),
    export_c_func!(objc_retain(_)),
    export_c_func!(objc_release(_)),
    export_c_func!(objc_autorelease(_)),
    export_c_func!(objc_retainAutorelease(_)),
    export_c_func!(objc_autoreleaseReturnValue(_)),
    export_c_func!(objc_retainAutoreleaseReturnValue(_)),
    export_c_func!(objc_retainAutoreleasedReturnValue(_)),
    export_c_func!(objc_retainBlock(_)),
    export_c_func!(objc_storeStrong(_, _)),
];
