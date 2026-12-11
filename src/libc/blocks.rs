/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! The blocks runtime (`libclosure`) and the little of Grand Central Dispatch
//! that goes with it.
//!
//! A block is a structure the compiler lays out in the app: a class pointer,
//! flags, the function to call and a descriptor, followed by the captured
//! variables. It starts on the stack and is copied to the heap by whoever
//! keeps it. See the [block ABI](https://clang.llvm.org/docs/Block-ABI-Apple.html).
//!
//! Only the main queue exists. A block given to `dispatch_async` for any
//! queue runs on the main thread, on the next turn of the main run loop.

use crate::abi::{CallFromHost, GuestFunction};
use crate::dyld::{ConstantExports, FunctionExports, HostConstant};
use crate::export_c_func;
use crate::mem::{ConstVoidPtr, GuestUSize, MutPtr, MutVoidPtr};
use crate::objc::{id, objc_classes, release, retain, Class, ClassExports, NSZonePtr};
use crate::Environment;
use std::collections::VecDeque;

pub const STACK_BLOCK_CLASS: &str = "_touchHLE_NSStackBlock";
pub const MALLOC_BLOCK_CLASS: &str = "_touchHLE_NSMallocBlock";
pub const GLOBAL_BLOCK_CLASS: &str = "_touchHLE_NSGlobalBlock";

/// The host class that stands for one of the `_NSConcrete…Block` symbols,
/// which are the class objects that blocks point at.
pub fn class_for_symbol(symbol: &str) -> Option<&'static str> {
    match symbol {
        "__NSConcreteStackBlock" => Some(STACK_BLOCK_CLASS),
        "__NSConcreteMallocBlock" => Some(MALLOC_BLOCK_CLASS),
        "__NSConcreteGlobalBlock" => Some(GLOBAL_BLOCK_CLASS),
        _ => None,
    }
}

const BLOCK_REFCOUNT_MASK: i32 = 0xfffe;
const BLOCK_NEEDS_FREE: i32 = 1 << 24;
const BLOCK_HAS_COPY_DISPOSE: i32 = 1 << 25;
const BLOCK_IS_GLOBAL: i32 = 1 << 28;

const BLOCK_FIELD_IS_OBJECT: i32 = 3;
const BLOCK_FIELD_IS_BLOCK: i32 = 7;
const BLOCK_FIELD_IS_BYREF: i32 = 8;
const BLOCK_BYREF_CALLER: i32 = 128;

const BLOCK_FLAGS: GuestUSize = 4;
const BLOCK_INVOKE: GuestUSize = 12;
const BLOCK_DESCRIPTOR: GuestUSize = 16;
const DESCRIPTOR_SIZE: GuestUSize = 4;
const DESCRIPTOR_COPY_HELPER: GuestUSize = 8;
const DESCRIPTOR_DISPOSE_HELPER: GuestUSize = 12;

const BYREF_FORWARDING: GuestUSize = 4;
const BYREF_FLAGS: GuestUSize = 8;
const BYREF_SIZE: GuestUSize = 12;
const BYREF_KEEP_HELPER: GuestUSize = 16;
const BYREF_DESTROY_HELPER: GuestUSize = 20;

const DISPATCH_QUEUE_SIZE: GuestUSize = 64;

#[derive(Default)]
pub struct State {
    /// Copied blocks waiting to run on the main thread.
    pending: VecDeque<MutVoidPtr>,
}

fn field<T>(structure: MutVoidPtr, offset: GuestUSize) -> MutPtr<T> {
    (structure.cast::<u8>() + offset).cast()
}

/// `Block_copy`: the block itself if it is already on the heap or is global,
/// otherwise a copy on the heap.
pub fn block_copy(env: &mut Environment, block: MutVoidPtr) -> MutVoidPtr {
    if block.is_null() {
        return block;
    }
    let flags: i32 = env.mem.read(field(block, BLOCK_FLAGS));
    if flags & BLOCK_IS_GLOBAL != 0 {
        return block;
    }
    if flags & BLOCK_NEEDS_FREE != 0 {
        env.mem.write(field(block, BLOCK_FLAGS), flags + 2);
        return block;
    }

    let descriptor: MutVoidPtr = env.mem.read(field(block, BLOCK_DESCRIPTOR));
    let size: GuestUSize = env.mem.read(field(descriptor, DESCRIPTOR_SIZE));
    let copy = env.mem.alloc(size);
    env.mem.memmove(copy, block.cast_const(), size);
    let class = env.objc.get_known_class(MALLOC_BLOCK_CLASS, &mut env.mem);
    env.mem.write(copy.cast::<Class>(), class);
    env.mem.write(
        field(copy, BLOCK_FLAGS),
        (flags & !BLOCK_REFCOUNT_MASK) | BLOCK_NEEDS_FREE | 2,
    );
    if flags & BLOCK_HAS_COPY_DISPOSE != 0 {
        let helper: GuestFunction = env.mem.read(field(descriptor, DESCRIPTOR_COPY_HELPER));
        () = helper.call_from_host(env, (copy, block));
    }
    copy
}

/// `Block_release`.
pub fn block_release(env: &mut Environment, block: MutVoidPtr) {
    if block.is_null() {
        return;
    }
    let flags: i32 = env.mem.read(field(block, BLOCK_FLAGS));
    if flags & BLOCK_IS_GLOBAL != 0 || flags & BLOCK_NEEDS_FREE == 0 {
        return;
    }
    assert!(flags & BLOCK_REFCOUNT_MASK != 0);
    let flags = flags - 2;
    env.mem.write(field(block, BLOCK_FLAGS), flags);
    if flags & BLOCK_REFCOUNT_MASK != 0 {
        return;
    }
    if flags & BLOCK_HAS_COPY_DISPOSE != 0 {
        let descriptor: MutVoidPtr = env.mem.read(field(block, BLOCK_DESCRIPTOR));
        let helper: GuestFunction = env.mem.read(field(descriptor, DESCRIPTOR_DISPOSE_HELPER));
        () = helper.call_from_host(env, (block,));
    }
    env.mem.free(block);
}

/// Call a block that takes no arguments.
pub fn invoke_block(env: &mut Environment, block: MutVoidPtr) {
    let invoke: GuestFunction = env.mem.read(field(block, BLOCK_INVOKE));
    () = invoke.call_from_host(env, (block,));
}

/// Call a block that takes one object.
pub fn invoke_block_with_object(env: &mut Environment, block: MutVoidPtr, object: id) {
    let invoke: GuestFunction = env.mem.read(field(block, BLOCK_INVOKE));
    () = invoke.call_from_host(env, (block, object));
}

/// Call a block that takes two objects.
pub fn invoke_block_with_objects(env: &mut Environment, block: MutVoidPtr, first: id, second: id) {
    let invoke: GuestFunction = env.mem.read(field(block, BLOCK_INVOKE));
    () = invoke.call_from_host(env, (block, first, second));
}

/// Move a `__block` variable to the heap the first time a block that uses it
/// is copied.
fn byref_copy(env: &mut Environment, byref: MutVoidPtr) -> MutVoidPtr {
    let current: MutVoidPtr = env.mem.read(field(byref, BYREF_FORWARDING));
    let flags: i32 = env.mem.read(field(current, BYREF_FLAGS));
    if flags & BLOCK_NEEDS_FREE != 0 {
        env.mem.write(field(current, BYREF_FLAGS), flags + 2);
        return current;
    }

    let size: GuestUSize = env.mem.read(field(current, BYREF_SIZE));
    let copy = env.mem.alloc(size);
    env.mem.memmove(copy, current.cast_const(), size);
    // One reference for the stack frame and one for the block.
    env.mem.write(
        field(copy, BYREF_FLAGS),
        (flags & !BLOCK_REFCOUNT_MASK) | BLOCK_NEEDS_FREE | 4,
    );
    env.mem.write(field(copy, BYREF_FORWARDING), copy);
    env.mem.write(field(current, BYREF_FORWARDING), copy);
    if flags & BLOCK_HAS_COPY_DISPOSE != 0 {
        let helper: GuestFunction = env.mem.read(field(current, BYREF_KEEP_HELPER));
        () = helper.call_from_host(env, (copy, current));
    }
    copy
}

fn byref_release(env: &mut Environment, byref: MutVoidPtr) {
    let current: MutVoidPtr = env.mem.read(field(byref, BYREF_FORWARDING));
    let flags: i32 = env.mem.read(field(current, BYREF_FLAGS));
    if flags & BLOCK_NEEDS_FREE == 0 {
        return;
    }
    assert!(flags & BLOCK_REFCOUNT_MASK != 0);
    let flags = flags - 2;
    env.mem.write(field(current, BYREF_FLAGS), flags);
    if flags & BLOCK_REFCOUNT_MASK != 0 {
        return;
    }
    if flags & BLOCK_HAS_COPY_DISPOSE != 0 {
        let helper: GuestFunction = env.mem.read(field(current, BYREF_DESTROY_HELPER));
        () = helper.call_from_host(env, (current,));
    }
    env.mem.free(current);
}

fn _Block_copy(env: &mut Environment, block: MutVoidPtr) -> MutVoidPtr {
    block_copy(env, block)
}

fn _Block_release(env: &mut Environment, block: MutVoidPtr) {
    block_release(env, block)
}

/// Called by the helper functions the compiler writes for a block, to take
/// ownership of one captured variable.
fn _Block_object_assign(
    env: &mut Environment,
    destination: MutPtr<MutVoidPtr>,
    object: MutVoidPtr,
    flags: i32,
) {
    let value = if flags & BLOCK_BYREF_CALLER != 0 {
        object
    } else if flags & BLOCK_FIELD_IS_BYREF != 0 {
        byref_copy(env, object)
    } else if flags & BLOCK_FIELD_IS_BLOCK == BLOCK_FIELD_IS_BLOCK {
        block_copy(env, object)
    } else if flags & BLOCK_FIELD_IS_OBJECT == BLOCK_FIELD_IS_OBJECT {
        retain(env, object.cast());
        object
    } else {
        object
    };
    env.mem.write(destination, value);
}

fn _Block_object_dispose(env: &mut Environment, object: MutVoidPtr, flags: i32) {
    if flags & BLOCK_BYREF_CALLER != 0 {
    } else if flags & BLOCK_FIELD_IS_BYREF != 0 {
        byref_release(env, object);
    } else if flags & BLOCK_FIELD_IS_BLOCK == BLOCK_FIELD_IS_BLOCK {
        block_release(env, object);
    } else if flags & BLOCK_FIELD_IS_OBJECT == BLOCK_FIELD_IS_OBJECT {
        release(env, object.cast());
    }
}

fn dispatch_async(env: &mut Environment, _queue: MutVoidPtr, block: MutVoidPtr) {
    let block = block_copy(env, block);
    env.libc_state.blocks.pending.push_back(block);
}

/// Run the blocks that were waiting when this was called. To be called on the
/// main thread by its run loop.
pub fn run_pending_blocks(env: &mut Environment) {
    let pending = std::mem::take(&mut env.libc_state.blocks.pending);
    for block in pending {
        invoke_block(env, block);
        block_release(env, block);
    }
}

pub const CONSTANTS: ConstantExports = &[(
    "__dispatch_main_q",
    HostConstant::Custom(|env: &mut Environment| -> ConstVoidPtr {
        let queue = env.mem.alloc(DISPATCH_QUEUE_SIZE);
        env.mem
            .bytes_at_mut(queue.cast(), DISPATCH_QUEUE_SIZE)
            .fill(0);
        queue.cast_const()
    }),
)];

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(_Block_copy(_)),
    export_c_func!(_Block_release(_)),
    export_c_func!(_Block_object_assign(_, _, _)),
    export_c_func!(_Block_object_dispose(_, _)),
    export_c_func!(dispatch_async(_, _)),
];

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

// Blocks are not made by `alloc`, so these classes have no host objects and
// keep the reference count in the block itself.
@implementation _touchHLE_NSBlock: NSObject

- (id)copy {
    block_copy(env, this.cast()).cast()
}
- (id)copyWithZone:(NSZonePtr)_zone {
    block_copy(env, this.cast()).cast()
}
- (id)retain {
    let flags: i32 = env.mem.read(field(this.cast(), BLOCK_FLAGS));
    if flags & BLOCK_NEEDS_FREE != 0 {
        block_copy(env, this.cast());
    }
    this
}
- (())release {
    block_release(env, this.cast());
}
- (())dealloc {
}

@end

@implementation _touchHLE_NSStackBlock: _touchHLE_NSBlock
@end

@implementation _touchHLE_NSMallocBlock: _touchHLE_NSBlock
@end

@implementation _touchHLE_NSGlobalBlock: _touchHLE_NSBlock
@end

};
