/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `NSStream` and `NSOutputStream`. Only streams to memory exist.

use super::{ns_string, NSInteger, NSUInteger};
use crate::mem::ConstPtr;
use crate::objc::{
    id, msg, msg_class, nil, objc_classes, todo_objc_setter, ClassExports, HostObject, NSZonePtr,
};

type NSStreamStatus = NSUInteger;
const NSStreamStatusNotOpen: NSStreamStatus = 0;
const NSStreamStatusOpen: NSStreamStatus = 2;
const NSStreamStatusClosed: NSStreamStatus = 6;

struct OutputStreamHostObject {
    written: Vec<u8>,
    status: NSStreamStatus,
}
impl HostObject for OutputStreamHostObject {}
impl Default for OutputStreamHostObject {
    fn default() -> Self {
        OutputStreamHostObject {
            written: Vec::new(),
            status: NSStreamStatusNotOpen,
        }
    }
}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation NSStream: NSObject
@end

@implementation NSOutputStream: NSStream

+ (id)allocWithZone:(NSZonePtr)_zone {
    let host_object = Box::<OutputStreamHostObject>::default();
    env.objc.alloc_object(this, host_object, &mut env.mem)
}

+ (id)outputStreamToMemory {
    let new: id = msg![env; this alloc];
    let new: id = msg![env; new initToMemory];
    crate::objc::autorelease(env, new)
}

- (id)initToMemory {
    this
}

- (())open {
    env.objc.borrow_mut::<OutputStreamHostObject>(this).status = NSStreamStatusOpen;
}

- (())close {
    env.objc.borrow_mut::<OutputStreamHostObject>(this).status = NSStreamStatusClosed;
}

- (NSStreamStatus)streamStatus {
    env.objc.borrow::<OutputStreamHostObject>(this).status
}

- (id)streamError {
    nil
}

- (bool)hasSpaceAvailable {
    true
}

- (NSInteger)write:(ConstPtr<u8>)buffer
         maxLength:(NSUInteger)length {
    let host_object = env.objc.borrow::<OutputStreamHostObject>(this);
    if host_object.status != NSStreamStatusOpen {
        return -1;
    }
    let bytes = if length == 0 {
        Vec::new()
    } else {
        env.mem.bytes_at(buffer, length).to_vec()
    };
    env.objc
        .borrow_mut::<OutputStreamHostObject>(this)
        .written
        .extend_from_slice(&bytes);
    length.try_into().unwrap()
}

// The only property is the data written so far.
- (id)propertyForKey:(id)key { // NSString *
    if ns_string::to_rust_string(env, key) != "NSStreamDataWrittenToMemoryStreamKey" {
        return nil;
    }
    let written = env.objc.borrow::<OutputStreamHostObject>(this).written.clone();
    let length: NSUInteger = written.len().try_into().unwrap();
    let bytes = env.mem.alloc(length.max(1));
    env.mem.bytes_at_mut(bytes.cast(), length).copy_from_slice(&written);
    msg_class![env; NSData dataWithBytesNoCopy:bytes length:length]
}

- (())setDelegate:(id)delegate {
    todo_objc_setter!(this, delegate);
}

- (())scheduleInRunLoop:(id)_run_loop // NSRunLoop *
                forMode:(id)_mode {} // NSString *

- (())removeFromRunLoop:(id)_run_loop // NSRunLoop *
                forMode:(id)_mode {} // NSString *

@end

};
