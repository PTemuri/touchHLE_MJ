/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Sharing: the compose sheets of the Twitter and Social frameworks, and what
//! they have in common with `MFMailComposeViewController` and
//! `UIActivityViewController`.
//!
//! A sheet hands its text and links to the host system's share sheet when it
//! appears, and touchHLE posts and sends nothing itself. The app is then told
//! that the sheet was cancelled, because whether the user went on to post is
//! not known.

use crate::abi::CallFromHost;
use crate::dyld::{ConstantExports, HostConstant, HostDylib};
use crate::frameworks::foundation::{ns_string, NSInteger, NSTimeInterval};
use crate::libc::blocks::{block_copy, block_function, block_release};
use crate::mem::MutVoidPtr;
use crate::objc::{id, msg, msg_super, nil, objc_classes, ClassExports};
use crate::Environment;
use std::collections::HashMap;

pub const TWITTER_DYLIB: HostDylib = HostDylib {
    path: "/System/Library/Frameworks/Twitter.framework/Twitter",
    aliases: &[],
    class_exports: &[TWITTER_CLASSES],
    constant_exports: &[],
    function_exports: &[],
};

pub const SOCIAL_DYLIB: HostDylib = HostDylib {
    path: "/System/Library/Frameworks/Social.framework/Social",
    aliases: &[],
    class_exports: &[SOCIAL_CLASSES],
    constant_exports: &[SOCIAL_CONSTANTS],
    function_exports: &[],
};

const SOCIAL_CONSTANTS: ConstantExports = &[
    (
        "_SLServiceTypeFacebook",
        HostConstant::NSString("com.apple.social.facebook"),
    ),
    (
        "_SLServiceTypeTwitter",
        HostConstant::NSString("com.apple.social.twitter"),
    ),
    (
        "_SLServiceTypeSinaWeibo",
        HostConstant::NSString("com.apple.social.sinaweibo"),
    ),
    (
        "_SLServiceTypeTencentWeibo",
        HostConstant::NSString("com.apple.social.tencentweibo"),
    ),
];

/// `TWTweetComposeViewControllerResultCancelled` and
/// `SLComposeViewControllerResultCancelled`.
const COMPOSE_RESULT_CANCELLED: NSInteger = 0;

#[derive(Default)]
pub struct State {
    sheets: HashMap<id, Sheet>,
}

#[derive(Default)]
struct Sheet {
    subject: String,
    text: String,
    links: Vec<String>,
    /// Copied block.
    completion_handler: MutVoidPtr,
    shared: bool,
}

fn sheet(env: &mut Environment, controller: id) -> &mut Sheet {
    env.framework_state
        .social
        .sheets
        .entry(controller)
        .or_default()
}

fn string(env: &mut Environment, string: id) -> String {
    if string == nil {
        String::new()
    } else {
        ns_string::to_rust_string(env, string).into_owned()
    }
}

pub fn set_subject(env: &mut Environment, controller: id, subject: id) {
    let subject = string(env, subject);
    sheet(env, controller).subject = subject;
}

pub fn set_text(env: &mut Environment, controller: id, text: String) {
    sheet(env, controller).text = text;
}

/// Add an `NSURL` or `NSString` link.
pub fn add_link(env: &mut Environment, controller: id, link: id) {
    if link == nil {
        return;
    }
    let link: id = msg![env; link description];
    let link = string(env, link);
    if !link.is_empty() {
        sheet(env, controller).links.push(link);
    }
}

pub fn remove_links(env: &mut Environment, controller: id) {
    sheet(env, controller).links.clear();
}

pub fn set_completion_handler(env: &mut Environment, controller: id, handler: MutVoidPtr) {
    let handler = block_copy(env, handler);
    let old = std::mem::replace(&mut sheet(env, controller).completion_handler, handler);
    block_release(env, old);
}

/// The completion handler, if the app set one.
pub fn completion_handler(env: &mut Environment, controller: id) -> Option<MutVoidPtr> {
    let handler = sheet(env, controller).completion_handler;
    (!handler.is_null()).then_some(handler)
}

/// Called when the controller is deallocated.
pub fn forget(env: &mut Environment, controller: id) {
    if let Some(sheet) = env.framework_state.social.sheets.remove(&controller) {
        block_release(env, sheet.completion_handler);
    }
}

/// Called when the controller's view has appeared: share once the app is
/// done presenting it, by sending the controller `_touchHLE_share`.
pub fn appeared(env: &mut Environment, controller: id) {
    if std::mem::replace(&mut sheet(env, controller).shared, true) {
        return;
    }
    let selector = env.objc.lookup_selector("_touchHLE_share").unwrap();
    let delay: NSTimeInterval = 0.0;
    () = msg![env; controller performSelector:selector withObject:nil afterDelay:delay];
}

/// Hand the sheet's text and links to the host system.
pub fn share(env: &mut Environment, controller: id) {
    let Sheet {
        subject,
        text,
        links,
        ..
    } = sheet(env, controller);
    let subject = subject.clone();
    let text = text
        .lines()
        .map(str::trim_end)
        .chain(links.iter().map(String::as_str))
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    match crate::window::share_text(env, &subject, &text) {
        Ok(()) => echo!(
            "The app shares {:?} {:?}: handed to the system.",
            subject,
            text
        ),
        Err(e) => echo!(
            "The app shares {:?} {:?}, which failed: {}",
            subject,
            text,
            e
        ),
    }
}

/// Close a presented controller, as the default completion handlers do.
pub fn dismiss(env: &mut Environment, controller: id) {
    () = msg![env; controller dismissModalViewControllerAnimated:true];
}

/// Share, then tell the app through its completion handler that the sheet was
/// cancelled, or close the sheet if it has none.
fn share_from_compose_sheet(env: &mut Environment, controller: id) {
    share(env, controller);
    match completion_handler(env, controller) {
        Some(handler) => {
            let invoke = block_function(env, handler);
            () = invoke.call_from_host(env, (handler, COMPOSE_RESULT_CANCELLED));
        }
        None => dismiss(env, controller),
    }
}

/// The text of an HTML message body, roughly.
pub fn text_from_html(html: &str) -> String {
    let mut text = String::new();
    let mut rest = html;
    while let Some(start) = rest.find('<') {
        text.push_str(&rest[..start]);
        let Some(end) = rest[start..].find('>') else {
            rest = "";
            break;
        };
        let tag = rest[start + 1..start + end]
            .trim_start_matches('/')
            .to_lowercase();
        if tag.starts_with("br") || tag.starts_with('p') || tag.starts_with("div") {
            text.push('\n');
        }
        rest = &rest[start + end + 1..];
    }
    text.push_str(rest);
    text.replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
}

const TWITTER_CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation TWTweetComposeViewController: UIViewController

+ (bool)canSendTweet {
    true
}

- (bool)setInitialText:(id)text {
    let text = string(env, text);
    set_text(env, this, text);
    true
}
- (bool)addURL:(id)url {
    add_link(env, this, url);
    true
}
- (bool)removeAllURLs {
    remove_links(env, this);
    true
}
- (bool)addImage:(id)_image {
    true
}
- (bool)removeAllImages {
    true
}
- (())setCompletionHandler:(MutVoidPtr)handler {
    set_completion_handler(env, this, handler);
}

- (())viewDidAppear:(bool)animated {
    () = msg_super![env; this viewDidAppear:animated];
    appeared(env, this);
}
- (())_touchHLE_share {
    share_from_compose_sheet(env, this);
}

- (())dealloc {
    forget(env, this);
    msg_super![env; this dealloc]
}

@end

};

const SOCIAL_CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation SLComposeViewController: UIViewController

+ (bool)isAvailableForServiceType:(id)_service_type {
    true
}

+ (id)composeViewControllerForServiceType:(id)_service_type {
    let controller: id = msg![env; this alloc];
    let controller: id = msg![env; controller init];
    crate::objc::autorelease(env, controller)
}

- (bool)setInitialText:(id)text {
    let text = string(env, text);
    set_text(env, this, text);
    true
}
- (bool)addURL:(id)url {
    add_link(env, this, url);
    true
}
- (bool)removeAllURLs {
    remove_links(env, this);
    true
}
- (bool)addImage:(id)_image {
    true
}
- (bool)removeAllImages {
    true
}
- (())setCompletionHandler:(MutVoidPtr)handler {
    set_completion_handler(env, this, handler);
}

- (())viewDidAppear:(bool)animated {
    () = msg_super![env; this viewDidAppear:animated];
    appeared(env, this);
}
- (())_touchHLE_share {
    share_from_compose_sheet(env, this);
}

- (())dealloc {
    forget(env, this);
    msg_super![env; this dealloc]
}

@end

};
