/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */

use super::{NSInteger, NSUInteger};
use crate::objc::{id, msg, msg_class, nil, objc_classes, ClassExports, SEL};

type NSOperationQueuePriority = NSInteger;
const NSOperationQueuePriorityNormal: NSOperationQueuePriority = 0;

const NSOperationQueueDefaultMaxConcurrentOperationCount: NSInteger = -1;

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation NSOperation: NSObject

- (())start {
    let cancelled: bool = msg![env; this isCancelled];
    if !cancelled {
        () = msg![env; this main];
    }
}
- (())main {}

- (bool)isCancelled {
    false
}
- (())cancel {}
- (bool)isExecuting {
    false
}
- (bool)isFinished {
    false
}
- (bool)isConcurrent {
    false
}
- (bool)isReady {
    true
}

- (())addDependency:(id)_operation {}
- (NSOperationQueuePriority)queuePriority {
    NSOperationQueuePriorityNormal
}
- (())setQueuePriority:(NSOperationQueuePriority)_priority {}

@end

@implementation NSOperationQueue: NSObject

- (())addOperation:(id)operation {
    let start: SEL = env.objc.register_host_selector("start".to_string(), &mut env.mem);
    () = msg![env; operation performSelectorOnMainThread:start
                                              withObject:nil
                                           waitUntilDone:false];
}

- (NSInteger)maxConcurrentOperationCount {
    NSOperationQueueDefaultMaxConcurrentOperationCount
}
- (())setMaxConcurrentOperationCount:(NSInteger)_count {}

- (bool)isSuspended {
    false
}
- (())setSuspended:(bool)_suspended {}

- (())cancelAllOperations {}
- (())waitUntilAllOperationsAreFinished {}

- (id)operations {
    msg_class![env; NSArray array]
}
- (NSUInteger)operationCount {
    0
}

@end

};
