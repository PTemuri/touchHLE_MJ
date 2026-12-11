/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `UIWebView`.

use crate::frameworks::core_graphics::CGRect;
use crate::frameworks::foundation::ns_string::{self, to_rust_string};
use crate::frameworks::uikit::ui_font::UITextAlignmentCenter;
use crate::objc::{
    id, impl_HostObject_with_superclass, msg, msg_class, msg_super, nil, objc_classes, release,
    ClassExports, NSZonePtr,
};
use crate::Environment;
use std::borrow::Cow;

#[derive(Default)]
pub struct UIWebViewHostObject {
    superclass: super::UIViewHostObject,
    /// Weak reference
    delegate: id,
}
impl_HostObject_with_superclass!(UIWebViewHostObject);

/// Show a line of text in the middle of the web view, in place of the page.
fn show_note(env: &mut Environment, web_view: id, text: &str) {
    let bounds: CGRect = msg![env; web_view bounds];
    let label: id = msg_class![env; UILabel alloc];
    let label: id = msg![env; label initWithFrame:bounds];
    let text = ns_string::from_rust_string(env, text.to_string());
    () = msg![env; label setText:text];
    release(env, text);
    () = msg![env; label setTextAlignment:UITextAlignmentCenter];
    () = msg![env; label setNumberOfLines:0];
    let color: id = msg_class![env; UIColor grayColor];
    () = msg![env; label setTextColor:color];
    let color: id = msg_class![env; UIColor clearColor];
    () = msg![env; label setBackgroundColor:color];
    () = msg![env; web_view addSubview:label];
    release(env, label);
}

/// Whether a page is where an app signs its user in to a service, which hands
/// the result back to the app's web view and cannot work in a browser.
fn is_sign_in_page(url: &str) -> bool {
    let url = url.to_lowercase();
    let (path, query) = url.split_once('?').unwrap_or((&url, ""));
    query
        .split('&')
        .any(|parameter| parameter.starts_with("redirect_uri="))
        || ["/oauth", "/authorize", "/login"]
            .iter()
            .any(|part| path.contains(part))
}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation UIWebView: UIView

+ (id)allocWithZone:(NSZonePtr)_zone {
    let host_object = Box::<UIWebViewHostObject>::default();
    env.objc.alloc_object(this, host_object, &mut env.mem)
}

// NSCoding implementation
- (id)initWithCoder:(id)coder {
    msg_super![env; this initWithCoder:coder]
}

- (())setScalesPageToFit:(bool)_scales {
    // TODO
}
- (id)delegate {
    env.objc.borrow::<UIWebViewHostObject>(this).delegate
}
- (())setDelegate:(id)delegate {
    env.objc.borrow_mut::<UIWebViewHostObject>(this).delegate = delegate;
}
- (())loadRequest:(id)request { // NSURLRequest*
    let url_string = if request != nil {
        let url = msg![env; request URL];
        let url_desc = msg![env; url description];
        to_rust_string(env, url_desc)
    } else {
        Cow::default()
    };
    // Web pages cannot be shown here. One the player asked for opens in the
    // device's browser instead, and the app waits behind it. A sign-in page
    // is not loaded: it could not hand its result back to the app.
    let is_web_page = url_string.starts_with("http://") || url_string.starts_with("https://");
    if is_web_page && is_sign_in_page(&url_string) {
        echo!("Web view sign-in page {:?} not loaded.", url_string);
        show_note(env, this, "Signing in to this service is not available.");
    } else if is_web_page {
        match crate::window::open_url(env, &url_string) {
            Ok(()) => {
                echo!("Web view page {:?} opened in the browser.", url_string);
                show_note(env, this, "The page has opened in the browser.");
            }
            Err(e) => echo!("Could not open web view page {:?} ({}).", url_string, e),
        }
    } else {
        log!("TODO: [(UIWebView*) {:?} loadRequest:{:?} ({})]", this, request, url_string);
    }
}
- (())loadHTMLString:(id)string // NSString*
             baseURL:(id)base_url { // NSURL*
    log!("TODO: [(UIWebView*) {:?} loadHTMLString:{:?} baseURL:{:?}]", this, string, base_url);
}
- (())stopLoading {
    // Nothing is ever loading.
}
- (())reload {
    log!("TODO: [(UIWebView*) {:?} reload]", this);
}
- (bool)isLoading {
    false
}
- (bool)canGoBack {
    false
}
- (bool)canGoForward {
    false
}
- (())goBack {
    // There is no history.
}
- (())goForward {
    // There is no history.
}

@end

};

#[cfg(test)]
mod tests {
    use super::is_sign_in_page;

    #[test]
    fn sign_in_pages() {
        assert!(is_sign_in_page(
            "https://m.facebook.com/dialog/oauth?sdk=ios&redirect_uri=fbconnect%3A%2F%2Fsuccess"
        ));
        assert!(is_sign_in_page(
            "https://api.twitter.com/oauth/authorize?oauth_token=x"
        ));
        assert!(!is_sign_in_page("http://www.youtube.com/getsetgames"));
        assert!(!is_sign_in_page("http://getsetgames.com/more/?login=1"));
    }
}
