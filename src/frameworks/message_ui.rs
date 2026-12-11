/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! The Message UI framework. The mail sheet hands its message to the host
//! system to share (see [crate::frameworks::social]).

use crate::dyld::HostDylib;
use crate::frameworks::foundation::{ns_string, NSInteger};
use crate::frameworks::social;
use crate::objc::{id, msg, msg_super, nil, objc_classes, ClassExports, SEL};

pub const DYLIB: HostDylib = HostDylib {
    path: "/System/Library/Frameworks/MessageUI.framework/MessageUI",
    aliases: &[],
    class_exports: &[CLASSES],
    constant_exports: &[],
    function_exports: &[],
};

const MFMailComposeResultCancelled: NSInteger = 0;

#[derive(Default)]
pub struct State {
    /// Weak references, by mail sheet.
    delegates: std::collections::HashMap<id, id>,
}

const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation MFMailComposeViewController: UINavigationController

+ (bool)canSendMail {
    true
}

- (id)mailComposeDelegate {
    env.framework_state.message_ui.delegates.get(&this).copied().unwrap_or(nil)
}
- (())setMailComposeDelegate:(id)delegate {
    env.framework_state.message_ui.delegates.insert(this, delegate);
}

- (())setSubject:(id)subject {
    social::set_subject(env, this, subject);
}
- (())setMessageBody:(id)body isHTML:(bool)is_html {
    let body = if body == nil { String::new() } else { ns_string::to_rust_string(env, body).into_owned() };
    let body = if is_html { social::text_from_html(&body) } else { body };
    social::set_text(env, this, body);
}
- (())setToRecipients:(id)_recipients {
}
- (())setCcRecipients:(id)_recipients {
}
- (())setBccRecipients:(id)_recipients {
}
- (())addAttachmentData:(id)_data mimeType:(id)_mime_type fileName:(id)_file_name {
}

- (())viewDidAppear:(bool)animated {
    () = msg_super![env; this viewDidAppear:animated];
    social::appeared(env, this);
}
- (())_touchHLE_share {
    social::share(env, this);
    let delegate: id = msg![env; this mailComposeDelegate];
    let selector: SEL = env
        .objc
        .register_host_selector("mailComposeController:didFinishWithResult:error:".to_string(), &mut env.mem);
    let responds = delegate != nil && {
        let responds: bool = msg![env; delegate respondsToSelector:selector];
        responds
    };
    if responds {
        let error: id = nil;
        () = msg![env; delegate mailComposeController:this
                                  didFinishWithResult:MFMailComposeResultCancelled
                                                error:error];
    } else {
        social::dismiss(env, this);
    }
}

- (())dealloc {
    env.framework_state.message_ui.delegates.remove(&this);
    social::forget(env, this);
    msg_super![env; this dealloc]
}

@end

};
