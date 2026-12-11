/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `UIActivityViewController`, which hands its text and links to the host
//! system to share (see [crate::frameworks::social]).

use crate::abi::CallFromHost;
use crate::frameworks::foundation::ns_string;
use crate::frameworks::social;
use crate::libc::blocks::block_function;
use crate::mem::MutVoidPtr;
use crate::objc::{id, msg, msg_class, msg_super, nil, objc_classes, ClassExports};

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation UIActivityViewController: UIViewController

- (id)initWithActivityItems:(id)items applicationActivities:(id)_activities {
    let this: id = msg_super![env; this init];
    let string_class: id = msg_class![env; NSString class];
    let url_class: id = msg_class![env; NSURL class];
    let count: crate::frameworks::foundation::NSUInteger = msg![env; items count];
    let mut texts = Vec::new();
    for index in 0..count {
        let item: id = msg![env; items objectAtIndex:index];
        let is_string: bool = msg![env; item isKindOfClass:string_class];
        let is_url: bool = msg![env; item isKindOfClass:url_class];
        if is_string {
            texts.push(ns_string::to_rust_string(env, item).into_owned());
        } else if is_url {
            social::add_link(env, this, item);
        }
    }
    social::set_text(env, this, texts.join("\n"));
    this
}

- (())setCompletionHandler:(MutVoidPtr)handler {
    social::set_completion_handler(env, this, handler);
}
- (())setExcludedActivityTypes:(id)_types {
}
// Not public, but apps set it with setValue:forKey:, and the mail activity
// uses it as the message's subject.
- (())setSubject:(id)subject {
    social::set_subject(env, this, subject);
}

- (())viewDidAppear:(bool)animated {
    () = msg_super![env; this viewDidAppear:animated];
    social::appeared(env, this);
}
- (())_touchHLE_share {
    social::share(env, this);
    social::dismiss(env, this);
    if let Some(handler) = social::completion_handler(env, this) {
        let invoke = block_function(env, handler);
        () = invoke.call_from_host(env, (handler, nil, false));
    }
}

- (())dealloc {
    social::forget(env, this);
    msg_super![env; this dealloc]
}

@end

};
