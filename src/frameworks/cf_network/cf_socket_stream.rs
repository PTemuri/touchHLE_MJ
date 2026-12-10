/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */

use crate::abi::GuestFunction;
use crate::dyld::{export_c_func, FunctionExports};
use crate::frameworks::core_foundation::cf_allocator::CFAllocatorRef;
use crate::frameworks::core_foundation::cf_string::CFStringRef;
use crate::frameworks::core_foundation::{CFIndex, CFOptionFlags, CFTypeRef};
use crate::frameworks::foundation::ns_string;
use crate::mem::{MutPtr, MutVoidPtr};
use crate::objc::msg_class;
use crate::Environment;

type CFHostRef = CFTypeRef;
type CFReadStreamRef = CFTypeRef;
type CFWriteStreamRef = CFTypeRef;
type CFRunLoopRef = CFTypeRef;

type CFStreamStatus = CFIndex;
const kCFStreamStatusOpening: CFStreamStatus = 1;

fn CFHostCreateWithName(
    env: &mut Environment,
    _allocator: CFAllocatorRef,
    hostname: CFStringRef,
) -> CFHostRef {
    log!(
        "TODO: CFHostCreateWithName('{}') -> dummy host",
        ns_string::to_rust_string(env, hostname),
    );
    msg_class![env; NSObject new]
}

fn write_dummy_streams(
    env: &mut Environment,
    read_stream: MutPtr<CFReadStreamRef>,
    write_stream: MutPtr<CFWriteStreamRef>,
) {
    if !read_stream.is_null() {
        let stream: CFReadStreamRef = msg_class![env; NSObject new];
        env.mem.write(read_stream, stream);
    }
    if !write_stream.is_null() {
        let stream: CFWriteStreamRef = msg_class![env; NSObject new];
        env.mem.write(write_stream, stream);
    }
}

fn CFStreamCreatePairWithSocketToCFHost(
    env: &mut Environment,
    _allocator: CFAllocatorRef,
    host: CFHostRef,
    port: i32,
    read_stream: MutPtr<CFReadStreamRef>,
    write_stream: MutPtr<CFWriteStreamRef>,
) {
    log!(
        "TODO: CFStreamCreatePairWithSocketToCFHost({:?}, {}) -> streams that never connect",
        host,
        port,
    );
    write_dummy_streams(env, read_stream, write_stream);
}

fn CFStreamCreatePairWithSocketToHost(
    env: &mut Environment,
    _allocator: CFAllocatorRef,
    host: CFStringRef,
    port: u32,
    read_stream: MutPtr<CFReadStreamRef>,
    write_stream: MutPtr<CFWriteStreamRef>,
) {
    log!(
        "TODO: CFStreamCreatePairWithSocketToHost('{}', {}) -> streams that never connect",
        ns_string::to_rust_string(env, host),
        port,
    );
    write_dummy_streams(env, read_stream, write_stream);
}

fn CFWriteStreamSetClient(
    _env: &mut Environment,
    stream: CFWriteStreamRef,
    _stream_events: CFOptionFlags,
    _client_callback: GuestFunction,
    _client_context: MutVoidPtr,
) -> bool {
    !stream.is_null()
}
fn CFWriteStreamSetProperty(
    _env: &mut Environment,
    stream: CFWriteStreamRef,
    _property_name: CFStringRef,
    _property_value: CFTypeRef,
) -> bool {
    !stream.is_null()
}

fn CFReadStreamScheduleWithRunLoop(
    _env: &mut Environment,
    _stream: CFReadStreamRef,
    _run_loop: CFRunLoopRef,
    _run_loop_mode: CFStringRef,
) {
}
fn CFReadStreamUnscheduleFromRunLoop(
    _env: &mut Environment,
    _stream: CFReadStreamRef,
    _run_loop: CFRunLoopRef,
    _run_loop_mode: CFStringRef,
) {
}
fn CFWriteStreamScheduleWithRunLoop(
    _env: &mut Environment,
    _stream: CFWriteStreamRef,
    _run_loop: CFRunLoopRef,
    _run_loop_mode: CFStringRef,
) {
}
fn CFWriteStreamUnscheduleFromRunLoop(
    _env: &mut Environment,
    _stream: CFWriteStreamRef,
    _run_loop: CFRunLoopRef,
    _run_loop_mode: CFStringRef,
) {
}

fn CFReadStreamOpen(_env: &mut Environment, stream: CFReadStreamRef) -> bool {
    !stream.is_null()
}
fn CFWriteStreamOpen(_env: &mut Environment, stream: CFWriteStreamRef) -> bool {
    !stream.is_null()
}
fn CFReadStreamGetStatus(_env: &mut Environment, _stream: CFReadStreamRef) -> CFStreamStatus {
    kCFStreamStatusOpening
}
fn CFWriteStreamGetStatus(_env: &mut Environment, _stream: CFWriteStreamRef) -> CFStreamStatus {
    kCFStreamStatusOpening
}
fn CFReadStreamHasBytesAvailable(_env: &mut Environment, _stream: CFReadStreamRef) -> bool {
    false
}
fn CFWriteStreamCanAcceptBytes(_env: &mut Environment, _stream: CFWriteStreamRef) -> bool {
    false
}
fn CFReadStreamClose(_env: &mut Environment, _stream: CFReadStreamRef) {}
fn CFWriteStreamClose(_env: &mut Environment, _stream: CFWriteStreamRef) {}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(CFHostCreateWithName(_, _)),
    export_c_func!(CFStreamCreatePairWithSocketToCFHost(_, _, _, _, _)),
    export_c_func!(CFStreamCreatePairWithSocketToHost(_, _, _, _, _)),
    export_c_func!(CFWriteStreamSetClient(_, _, _, _)),
    export_c_func!(CFWriteStreamSetProperty(_, _, _)),
    export_c_func!(CFReadStreamGetStatus(_)),
    export_c_func!(CFWriteStreamGetStatus(_)),
    export_c_func!(CFReadStreamHasBytesAvailable(_)),
    export_c_func!(CFWriteStreamCanAcceptBytes(_)),
    export_c_func!(CFReadStreamScheduleWithRunLoop(_, _, _)),
    export_c_func!(CFReadStreamUnscheduleFromRunLoop(_, _, _)),
    export_c_func!(CFWriteStreamScheduleWithRunLoop(_, _, _)),
    export_c_func!(CFWriteStreamUnscheduleFromRunLoop(_, _, _)),
    export_c_func!(CFReadStreamOpen(_)),
    export_c_func!(CFWriteStreamOpen(_)),
    export_c_func!(CFReadStreamClose(_)),
    export_c_func!(CFWriteStreamClose(_)),
];
