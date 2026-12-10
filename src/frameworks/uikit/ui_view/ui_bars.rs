/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */

use crate::frameworks::foundation::{NSInteger, NSUInteger};
use crate::objc::{id, nil, objc_classes, todo_objc_setter, ClassExports, SEL};

type UIBarButtonItemStyle = NSInteger;

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation UIToolbar: UIView

- (())setItems:(id)items {
    todo_objc_setter!(this, items);
}
- (())setItems:(id)_items animated:(bool)_animated {}
- (())setBarStyle:(NSInteger)style {
    todo_objc_setter!(this, style);
}
- (())setTintColor:(id)color {
    todo_objc_setter!(this, color);
}
- (())setTranslucent:(bool)translucent {
    todo_objc_setter!(this, translucent);
}

@end

@implementation UINavigationBar: UIView

- (())pushNavigationItem:(id)_item animated:(bool)_animated {}
- (id)popNavigationItemAnimated:(bool)_animated {
    nil
}
- (id)topItem {
    nil
}

- (())setItems:(id)items {
    todo_objc_setter!(this, items);
}
- (())setDelegate:(id)_delegate {}
- (())setBarStyle:(NSInteger)style {
    todo_objc_setter!(this, style);
}
- (())setTintColor:(id)color {
    todo_objc_setter!(this, color);
}
- (())setTranslucent:(bool)translucent {
    todo_objc_setter!(this, translucent);
}

@end

@implementation UIBarButtonItem: NSObject

- (id)initWithCoder:(id)_coder {
    this
}
- (id)initWithTitle:(id)_title
              style:(UIBarButtonItemStyle)_style
             target:(id)_target
             action:(SEL)_action {
    this
}
- (id)initWithImage:(id)_image
              style:(UIBarButtonItemStyle)_style
             target:(id)_target
             action:(SEL)_action {
    this
}
- (id)initWithBarButtonSystemItem:(NSInteger)_system_item
                           target:(id)_target
                           action:(SEL)_action {
    this
}
- (id)initWithCustomView:(id)_view {
    this
}

- (())setEnabled:(bool)enabled {
    todo_objc_setter!(this, enabled);
}
- (())setTitle:(id)title {
    todo_objc_setter!(this, title);
}
- (())setTarget:(id)_target {}
- (())setAction:(SEL)_action {}
- (())addTarget:(id)_target
         action:(SEL)_action
forControlEvents:(NSUInteger)_events {}
- (())setStyle:(UIBarButtonItemStyle)style {
    todo_objc_setter!(this, style);
}

@end

@implementation UINavigationItem: NSObject

- (id)initWithCoder:(id)_coder {
    this
}
- (id)initWithTitle:(id)_title {
    this
}

- (())setTitle:(id)title {
    todo_objc_setter!(this, title);
}
- (())setLeftBarButtonItem:(id)item {
    todo_objc_setter!(this, item);
}
- (())setRightBarButtonItem:(id)item {
    todo_objc_setter!(this, item);
}

@end

};
