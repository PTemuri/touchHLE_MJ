/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `NSUbiquitousKeyValueStore`: iCloud's key-value storage, which is never
//! available. Apps that use it fall back to local storage.

use crate::dyld::{ConstantExports, HostConstant};
use crate::objc::{id, nil, objc_classes, ClassExports};

pub const CONSTANTS: ConstantExports = &[
    (
        "_NSUbiquitousKeyValueStoreDidChangeExternallyNotification",
        HostConstant::NSString("NSUbiquitousKeyValueStoreDidChangeExternallyNotification"),
    ),
    (
        "_NSUbiquitousKeyValueStoreChangeReasonKey",
        HostConstant::NSString("NSUbiquitousKeyValueStoreChangeReasonKey"),
    ),
    (
        "_NSUbiquitousKeyValueStoreChangedKeysKey",
        HostConstant::NSString("NSUbiquitousKeyValueStoreChangedKeysKey"),
    ),
];

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation NSUbiquitousKeyValueStore: NSObject

+ (id)defaultStore {
    log_dbg!("[NSUbiquitousKeyValueStore defaultStore] => nil, iCloud is not available");
    nil
}

@end

};
