/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `UIPasteboard`.

use crate::frameworks::foundation::ns_string;
use crate::objc::{id, nil, objc_classes, ClassExports};

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation UIPasteboard: NSObject

+ (id)pasteboardWithName:(id)name // NSString *
                  create:(bool)create {
    let name = if name == nil {
        "(nil)".into()
    } else {
        ns_string::to_rust_string(env, name)
    };
    log!(
        "TODO: [UIPasteboard pasteboardWithName:{:?} create:{}] -> nil",
        name,
        create
    );
    nil
}

// TODO
@end

};
