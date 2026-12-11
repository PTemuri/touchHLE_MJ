/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `UIAlertView`, shown as a dialog of the host system.

use crate::frameworks::foundation::{ns_string, NSInteger, NSTimeInterval};
use crate::objc::{
    id, impl_HostObject_with_superclass, msg, msg_class, msg_super, nil, objc_classes, release,
    retain, ClassExports, NSZonePtr, SEL,
};
use crate::Environment;

pub struct UIAlertViewHostObject {
    superclass: super::UIViewHostObject,
    /// `NSString*`
    title: id,
    /// `NSString*`
    message: id,
    /// Weak reference
    delegate: id,
    /// `NSString*`s
    buttons: Vec<id>,
    cancel_button_index: NSInteger,
    visible: bool,
}
impl_HostObject_with_superclass!(UIAlertViewHostObject);
impl Default for UIAlertViewHostObject {
    fn default() -> Self {
        UIAlertViewHostObject {
            superclass: Default::default(),
            title: nil,
            message: nil,
            delegate: nil,
            buttons: Vec::new(),
            cancel_button_index: -1,
            visible: false,
        }
    }
}

fn host(env: &mut Environment, this: id) -> &mut UIAlertViewHostObject {
    env.objc.borrow_mut::<UIAlertViewHostObject>(this)
}

fn add_button(env: &mut Environment, this: id, title: id) -> NSInteger {
    if title == nil {
        return -1;
    }
    let title: id = msg![env; title copy];
    let buttons = &mut host(env, this).buttons;
    buttons.push(title);
    buttons.len() as NSInteger - 1
}

fn string(env: &mut Environment, string: id) -> String {
    if string == nil {
        String::new()
    } else {
        ns_string::to_rust_string(env, string).into_owned()
    }
}

fn tell_delegate(env: &mut Environment, this: id, selector_name: &str, index: Option<NSInteger>) {
    let delegate = host(env, this).delegate;
    if delegate == nil {
        return;
    }
    let selector: SEL = env
        .objc
        .register_host_selector(selector_name.to_string(), &mut env.mem);
    let responds: bool = msg![env; delegate respondsToSelector:selector];
    if !responds {
        return;
    }
    match index {
        Some(index) => {
            () = crate::objc::msg_send(env, (delegate, selector, this, index));
        }
        None => {
            () = crate::objc::msg_send(env, (delegate, selector, this));
        }
    }
}

/// Tell the delegate that a button was chosen and that the alert went away,
/// in the order iOS tells it.
fn dismiss(env: &mut Environment, this: id, index: NSInteger, clicked: bool) {
    if !host(env, this).visible {
        return;
    }
    host(env, this).visible = false;
    env.framework_state
        .uikit
        .ui_view
        .visible_alerts
        .retain(|&alert| alert != this);
    let subviews: id = msg![env; this subviews];
    let count: crate::frameworks::foundation::NSUInteger = msg![env; subviews count];
    for index in 0..count {
        let subview: id = msg![env; subviews objectAtIndex:index];
        let _: bool = msg![env; subview resignFirstResponder];
    }
    if clicked {
        tell_delegate(env, this, "alertView:clickedButtonAtIndex:", Some(index));
    }
    tell_delegate(
        env,
        this,
        "alertView:willDismissWithButtonIndex:",
        Some(index),
    );
    tell_delegate(
        env,
        this,
        "alertView:didDismissWithButtonIndex:",
        Some(index),
    );
    release(env, this);
}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation UIAlertView: UIView

+ (id)allocWithZone:(NSZonePtr)_zone {
    let host_object = Box::<UIAlertViewHostObject>::default();
    env.objc.alloc_object(this, host_object, &mut env.mem)
}

- (id)initWithTitle:(id)title
            message:(id)message
           delegate:(id)delegate
  cancelButtonTitle:(id)cancel_button_title
  otherButtonTitles:(id)first_other_title, ...others {
    let this: id = msg_super![env; this init];
    () = msg![env; this setTitle:title];
    () = msg![env; this setMessage:message];
    host(env, this).delegate = delegate;
    if cancel_button_title != nil {
        let index = add_button(env, this, cancel_button_title);
        host(env, this).cancel_button_index = index;
    }
    if first_other_title != nil {
        add_button(env, this, first_other_title);
        let mut others = others.start();
        loop {
            let other: id = others.next(env);
            if other == nil {
                break;
            }
            add_button(env, this, other);
        }
    }
    this
}

- (())dealloc {
    let host_object = host(env, this);
    let title = std::mem::replace(&mut host_object.title, nil);
    let message = std::mem::replace(&mut host_object.message, nil);
    let buttons = std::mem::take(&mut host_object.buttons);
    release(env, title);
    release(env, message);
    for button in buttons {
        release(env, button);
    }
    msg_super![env; this dealloc]
}

- (id)title {
    host(env, this).title
}
- (())setTitle:(id)title {
    let title: id = msg![env; title copy];
    let old = std::mem::replace(&mut host(env, this).title, title);
    release(env, old);
}

- (id)message {
    host(env, this).message
}
- (())setMessage:(id)message {
    let message: id = msg![env; message copy];
    let old = std::mem::replace(&mut host(env, this).message, message);
    release(env, old);
}

- (id)delegate {
    host(env, this).delegate
}
- (())setDelegate:(id)delegate {
    host(env, this).delegate = delegate;
}

- (NSInteger)addButtonWithTitle:(id)title {
    add_button(env, this, title)
}

- (NSInteger)numberOfButtons {
    host(env, this).buttons.len() as NSInteger
}

- (id)buttonTitleAtIndex:(NSInteger)index {
    host(env, this).buttons.get(index as usize).copied().unwrap_or(nil)
}

- (NSInteger)cancelButtonIndex {
    host(env, this).cancel_button_index
}
- (())setCancelButtonIndex:(NSInteger)index {
    host(env, this).cancel_button_index = index;
}

- (NSInteger)firstOtherButtonIndex {
    let host_object = host(env, this);
    (0..host_object.buttons.len() as NSInteger)
        .find(|&index| index != host_object.cancel_button_index)
        .unwrap_or(-1)
}

- (bool)isVisible {
    host(env, this).visible
}

- (())show {
    if host(env, this).visible {
        return;
    }
    retain(env, this);
    host(env, this).visible = true;
    env.framework_state.uikit.ui_view.visible_alerts.push(this);
    tell_delegate(env, this, "willPresentAlertView:", None);
    let selector = env.objc.lookup_selector("_touchHLE_present").unwrap();
    let delay: NSTimeInterval = 0.0;
    () = msg![env; this performSelector:selector withObject:nil afterDelay:delay];
}

- (())_touchHLE_present {
    if !host(env, this).visible {
        return;
    }
    tell_delegate(env, this, "didPresentAlertView:", None);
    let title = host(env, this).title;
    let title = string(env, title);
    let message = host(env, this).message;
    let message = string(env, message);
    let buttons = host(env, this).buttons.clone();
    let buttons: Vec<String> = buttons.into_iter().map(|button| string(env, button)).collect();
    let cancel = usize::try_from(host(env, this).cancel_button_index)
        .ok()
        .filter(|&index| index < buttons.len());
    echo!("The app shows an alert: {:?} {:?} {:?}", title, message, buttons);
    if buttons.is_empty() {
        return;
    }
    let choice = env.on_parent_stack_in_coroutine(|window, _| {
        window.show_alert(&title, &message, &buttons, cancel)
    });
    let index = choice.map_or(-1, |index| index as NSInteger);
    echo!("Alert button chosen: {}", index);
    dismiss(env, this, index, choice.is_some());
}

- (())dismissWithClickedButtonIndex:(NSInteger)index animated:(bool)_animated {
    dismiss(env, this, index, false);
}

@end

};

/// Show an alert of touchHLE's own, with one button that closes it, unless
/// the same message is already being shown.
pub fn show_host_alert(env: &mut Environment, title: &str, message: &str) {
    let visible = env.framework_state.uikit.ui_view.visible_alerts.clone();
    for alert in visible {
        let shown_message = host(env, alert).message;
        if string(env, shown_message) == message {
            return;
        }
    }
    let alert: id = msg_class![env; UIAlertView alloc];
    let alert: id = msg![env; alert init];
    let title = ns_string::from_rust_string(env, title.to_string());
    () = msg![env; alert setTitle:title];
    release(env, title);
    let message = ns_string::from_rust_string(env, message.to_string());
    () = msg![env; alert setMessage:message];
    release(env, message);
    let button = ns_string::get_static_str(env, "OK");
    let index: NSInteger = msg![env; alert addButtonWithTitle:button];
    () = msg![env; alert setCancelButtonIndex:index];
    () = msg![env; alert show];
    release(env, alert);
}
