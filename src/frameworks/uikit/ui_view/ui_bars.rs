/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `UIToolbar`, `UINavigationBar` and the items they show.
//!
//! The bars lay their items out as plain buttons on a flat background. They
//! do not draw the gradients and button borders of the real thing.

use super::ui_control::ui_button::UIButtonTypeCustom;
use super::ui_control::{UIControlEventTouchUpInside, UIControlStateNormal};
use super::UIViewHostObject;
use crate::frameworks::core_graphics::cg_image::{self, CGImageRef};
use crate::frameworks::core_graphics::{CGFloat, CGPoint, CGRect, CGSize};
use crate::frameworks::foundation::ns_string::get_static_str;
use crate::frameworks::foundation::{NSInteger, NSUInteger};
use crate::frameworks::uikit::ui_font::UITextAlignmentCenter;
use crate::image::Image;
use crate::objc::{
    autorelease, id, impl_HostObject_with_superclass, msg, msg_class, msg_send, msg_super, nil,
    objc_classes, release, retain, todo_objc_setter, ClassExports, HostObject, NSZonePtr, SEL,
};
use crate::Environment;

type UIBarButtonItemStyle = NSInteger;
const UIBarButtonItemStyleDone: UIBarButtonItemStyle = 2;

type UIBarButtonSystemItem = NSInteger;
const UIBarButtonSystemItemDone: UIBarButtonSystemItem = 0;
const UIBarButtonSystemItemFlexibleSpace: UIBarButtonSystemItem = 5;
const UIBarButtonSystemItemFixedSpace: UIBarButtonSystemItem = 6;

type UIBarStyle = NSInteger;
const UIBarStyleDefault: UIBarStyle = 0;

const EDGE_MARGIN: CGFloat = 6.0;
const ITEM_GAP: CGFloat = 8.0;
const TITLE_PADDING: CGFloat = 20.0;
const TITLE_BUTTON_HEIGHT: CGFloat = 30.0;
const TITLE_FONT_SIZE: CGFloat = 12.0;

/// Host object of both `UIToolbar` and `UINavigationBar`.
#[derive(Default)]
struct UIBarHostObject {
    superclass: UIViewHostObject,
    /// `NSArray*`, retained. Of `UIBarButtonItem*` for a toolbar and of
    /// `UINavigationItem*` for a navigation bar.
    items: id,
    /// The views made for bar button items, with the item each belongs to.
    /// The views are retained as subviews.
    item_views: Vec<(id, id)>,
    /// `UILabel*` of a navigation bar. Retained as a subview.
    title_label: id,
}
impl_HostObject_with_superclass!(UIBarHostObject);

#[derive(Default)]
struct UINavigationItemHostObject {
    /// `NSString*`, retained.
    title: id,
    /// `UIBarButtonItem*`, retained.
    left_bar_button_item: id,
    /// `UIBarButtonItem*`, retained.
    right_bar_button_item: id,
    /// The navigation bar showing this item. Weak reference.
    navigation_bar: id,
}
impl HostObject for UINavigationItemHostObject {}

const NAVIGATION_TITLE_FONT_SIZE: CGFloat = 20.0;

struct UIBarButtonItemHostObject {
    /// `NSString*`, retained.
    title: id,
    /// `UIImage*`, retained.
    image: id,
    /// `UIView*`, retained.
    custom_view: id,
    /// `UIColor*`, retained. The colour of the button of an item with a
    /// title.
    tint_color: id,
    system_item: Option<UIBarButtonSystemItem>,
    style: UIBarButtonItemStyle,
    width: CGFloat,
    enabled: bool,
    /// Weak reference.
    target: id,
    action: Option<SEL>,
    /// The button a toolbar made for this item. Weak reference.
    button: id,
}
impl HostObject for UIBarButtonItemHostObject {}
impl Default for UIBarButtonItemHostObject {
    fn default() -> Self {
        UIBarButtonItemHostObject {
            title: nil,
            image: nil,
            custom_view: nil,
            tint_color: nil,
            system_item: None,
            style: 0,
            width: 0.0,
            enabled: true,
            target: nil,
            action: None,
            button: nil,
        }
    }
}

fn system_item_title(system_item: UIBarButtonSystemItem) -> &'static str {
    match system_item {
        0 => "Done",
        1 => "Cancel",
        2 => "Edit",
        3 => "Save",
        4 => "+",
        7 => "Compose",
        8 => "Reply",
        9 => "Action",
        10 => "Organize",
        11 => "Bookmarks",
        12 => "Search",
        13 => "Refresh",
        14 => "Stop",
        15 => "Camera",
        16 => "Trash",
        17 => "Play",
        18 => "Pause",
        19 => "Rewind",
        20 => "Forward",
        _ => "?",
    }
}

/// Bars show only the shape of an item's image, in white.
fn white_silhouette(env: &mut Environment, image: id) -> id {
    let cg_image: CGImageRef = msg![env; image CGImage];
    let source = cg_image::borrow_image(&env.objc, cg_image);
    let dimensions = source.dimensions();
    let pixels = source
        .pixels()
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|pixel| [pixel[3]; 4])
        .collect();
    let silhouette = cg_image::from_image(env, Image::from_pixel_vec(pixels, dimensions));
    let new_image: id = msg_class![env; UIImage imageWithCGImage:silhouette];
    cg_image::CGImageRelease(env, silhouette);
    new_image
}

enum Slot {
    FlexibleSpace,
    FixedSpace(CGFloat),
    View {
        item: id,
        view: id,
        size: CGSize,
        is_button: bool,
    },
}

fn make_button(env: &mut Environment, bar: id, item: id) -> (id, CGSize) {
    let &UIBarButtonItemHostObject {
        title,
        image,
        tint_color,
        system_item,
        style,
        width,
        enabled,
        ..
    } = env.objc.borrow(item);
    let bounds: CGRect = msg![env; bar bounds];

    let button: id = msg_class![env; UIButton buttonWithType:UIButtonTypeCustom];
    let size = if image != nil {
        let image = white_silhouette(env, image);
        () = msg![env; button setImage:image forState:UIControlStateNormal];
        let image_size: CGSize = msg![env; image size];
        CGSize {
            width: if width > 0.0 {
                width
            } else {
                image_size.width + 12.0
            },
            height: bounds.size.height,
        }
    } else {
        let title = if title != nil {
            title
        } else {
            get_static_str(env, system_item.map_or("", system_item_title))
        };
        let font: id = msg_class![env; UIFont boldSystemFontOfSize:TITLE_FONT_SIZE];
        let label: id = msg![env; button titleLabel];
        () = msg![env; label setFont:font];
        () = msg![env; button setTitle:title forState:UIControlStateNormal];
        let white: id = msg_class![env; UIColor whiteColor];
        () = msg![env; button setTitleColor:white forState:UIControlStateNormal];
        let is_done =
            style == UIBarButtonItemStyleDone || system_item == Some(UIBarButtonSystemItemDone);
        let background: id = if tint_color != nil {
            tint_color
        } else if is_done {
            msg_class![env; UIColor colorWithRed:(0.22 as CGFloat)
                                           green:(0.45 as CGFloat)
                                            blue:(0.90 as CGFloat)
                                           alpha:(1.0 as CGFloat)]
        } else {
            msg_class![env; UIColor colorWithWhite:(1.0 as CGFloat) alpha:(0.18 as CGFloat)]
        };
        () = msg![env; button setBackgroundColor:background];
        let layer: id = msg![env; button layer];
        () = msg![env; layer setCornerRadius:(5.0 as CGFloat)];
        let text_size: CGSize = msg![env; title sizeWithFont:font];
        CGSize {
            width: (text_size.width + TITLE_PADDING).max(width),
            height: TITLE_BUTTON_HEIGHT.min(bounds.size.height),
        }
    };
    () = msg![env; button setEnabled:enabled];
    let tapped = env
        .objc
        .lookup_selector("_touchHLE_barButtonTapped:")
        .unwrap();
    () = msg![env; button addTarget:bar
                             action:tapped
                   forControlEvents:UIControlEventTouchUpInside];
    env.objc
        .borrow_mut::<UIBarButtonItemHostObject>(item)
        .button = button;
    (button, size)
}

/// `UIButton` gives its image view no frame of its own.
fn lay_out_button(env: &mut Environment, button: id) {
    () = msg![env; button layoutSubviews];
    let image: id = msg![env; button currentImage];
    if image == nil {
        return;
    }
    let image_size: CGSize = msg![env; image size];
    let bounds: CGRect = msg![env; button bounds];
    let frame = CGRect {
        origin: CGPoint {
            x: ((bounds.size.width - image_size.width) / 2.0).round(),
            y: ((bounds.size.height - image_size.height) / 2.0).round(),
        },
        size: image_size,
    };
    let image_view: id = msg![env; button imageView];
    () = msg![env; image_view setFrame:frame];
}

fn lay_out_items(env: &mut Environment, toolbar: id) {
    remove_item_views(env, toolbar);
    let items = env.objc.borrow::<UIBarHostObject>(toolbar).items;
    if items == nil {
        return;
    }

    let mut slots = Vec::new();
    let count: NSUInteger = msg![env; items count];
    for index in 0..count {
        let item: id = msg![env; items objectAtIndex:index];
        let &UIBarButtonItemHostObject {
            custom_view,
            system_item,
            width,
            ..
        } = env.objc.borrow(item);
        slots.push(match system_item {
            Some(UIBarButtonSystemItemFlexibleSpace) => Slot::FlexibleSpace,
            Some(UIBarButtonSystemItemFixedSpace) => Slot::FixedSpace(width),
            _ if custom_view != nil => {
                let bounds: CGRect = msg![env; custom_view bounds];
                Slot::View {
                    item,
                    view: custom_view,
                    size: bounds.size,
                    is_button: false,
                }
            }
            _ => {
                let (view, size) = make_button(env, toolbar, item);
                Slot::View {
                    item,
                    view,
                    size,
                    is_button: true,
                }
            }
        });
    }

    let bounds: CGRect = msg![env; toolbar bounds];
    let mut fixed_width = 2.0 * EDGE_MARGIN;
    let mut flexible_spaces = 0;
    let mut previous_was_view = false;
    for slot in &slots {
        match slot {
            Slot::FlexibleSpace => flexible_spaces += 1,
            Slot::FixedSpace(width) => fixed_width += width,
            Slot::View { size, .. } => {
                fixed_width += size.width + if previous_was_view { ITEM_GAP } else { 0.0 };
            }
        }
        previous_was_view = matches!(slot, Slot::View { .. });
    }
    let flexible_width = if flexible_spaces == 0 {
        0.0
    } else {
        ((bounds.size.width - fixed_width) / flexible_spaces as CGFloat).max(0.0)
    };

    let mut x = EDGE_MARGIN;
    let mut previous_was_view = false;
    let mut item_views = Vec::new();
    for slot in &slots {
        match *slot {
            Slot::FlexibleSpace => x += flexible_width,
            Slot::FixedSpace(width) => x += width,
            Slot::View {
                item,
                view,
                size,
                is_button,
            } => {
                if previous_was_view {
                    x += ITEM_GAP;
                }
                let frame = CGRect {
                    origin: CGPoint {
                        x: x.round(),
                        y: ((bounds.size.height - size.height) / 2.0).round(),
                    },
                    size,
                };
                () = msg![env; view setFrame:frame];
                if is_button {
                    lay_out_button(env, view);
                }
                () = msg![env; toolbar addSubview:view];
                item_views.push((view, item));
                x += size.width;
            }
        }
        previous_was_view = matches!(slot, Slot::View { .. });
    }
    env.objc.borrow_mut::<UIBarHostObject>(toolbar).item_views = item_views;
}

fn remove_item_views(env: &mut Environment, bar: id) {
    let host_object = env.objc.borrow_mut::<UIBarHostObject>(bar);
    for (view, item) in std::mem::take(&mut host_object.item_views) {
        env.objc
            .borrow_mut::<UIBarButtonItemHostObject>(item)
            .button = nil;
        () = msg![env; view removeFromSuperview];
    }
}

fn bar_button_tapped(env: &mut Environment, bar: id, button: id) {
    let host_object = env.objc.borrow::<UIBarHostObject>(bar);
    let Some(&(_, item)) = host_object
        .item_views
        .iter()
        .find(|&&(view, _)| view == button)
    else {
        return;
    };
    let &UIBarButtonItemHostObject { target, action, .. } = env.objc.borrow(item);
    match action {
        Some(action) if target != nil => () = msg_send(env, (target, action, item)),
        _ => {
            log!(
                "TODO: bar button item {:?} tapped, but it has no target",
                item
            );
        }
    }
}

/// Shows the top navigation item: its title in the middle and its bar button
/// items at the two ends.
fn lay_out_navigation_bar(env: &mut Environment, bar: id) {
    remove_item_views(env, bar);
    let &UIBarHostObject {
        items, title_label, ..
    } = env.objc.borrow(bar);
    let count: NSUInteger = if items == nil {
        0
    } else {
        msg![env; items count]
    };
    let bounds: CGRect = msg![env; bar bounds];

    let title_label = if title_label != nil {
        title_label
    } else {
        let label: id = msg_class![env; UILabel new];
        let clear: id = msg_class![env; UIColor clearColor];
        () = msg![env; label setBackgroundColor:clear];
        let white: id = msg_class![env; UIColor whiteColor];
        () = msg![env; label setTextColor:white];
        let font: id = msg_class![env; UIFont boldSystemFontOfSize:NAVIGATION_TITLE_FONT_SIZE];
        () = msg![env; label setFont:font];
        () = msg![env; label setTextAlignment:UITextAlignmentCenter];
        () = msg![env; bar addSubview:label];
        release(env, label);
        env.objc.borrow_mut::<UIBarHostObject>(bar).title_label = label;
        label
    };
    () = msg![env; title_label setFrame:bounds];
    if count == 0 {
        () = msg![env; title_label setText:nil];
        return;
    }

    let top_item: id = msg![env; items objectAtIndex:(count - 1)];
    let host_object = env.objc.borrow_mut::<UINavigationItemHostObject>(top_item);
    host_object.navigation_bar = bar;
    let &mut UINavigationItemHostObject {
        title,
        left_bar_button_item,
        right_bar_button_item,
        ..
    } = host_object;
    () = msg![env; title_label setText:title];

    let mut item_views = Vec::new();
    for (item, is_left) in [(left_bar_button_item, true), (right_bar_button_item, false)] {
        if item == nil {
            continue;
        }
        let (button, size) = make_button(env, bar, item);
        let frame = CGRect {
            origin: CGPoint {
                x: if is_left {
                    EDGE_MARGIN
                } else {
                    bounds.size.width - EDGE_MARGIN - size.width
                }
                .round(),
                y: ((bounds.size.height - size.height) / 2.0).round(),
            },
            size,
        };
        () = msg![env; button setFrame:frame];
        lay_out_button(env, button);
        () = msg![env; bar addSubview:button];
        item_views.push((button, item));
    }
    env.objc.borrow_mut::<UIBarHostObject>(bar).item_views = item_views;
}

fn set_bar_color(env: &mut Environment, bar: id, style: UIBarStyle, tint_color: id) {
    let color: id = if tint_color != nil {
        tint_color
    } else if style == UIBarStyleDefault {
        msg_class![env; UIColor colorWithRed:(0.43 as CGFloat)
                                       green:(0.52 as CGFloat)
                                        blue:(0.65 as CGFloat)
                                       alpha:(1.0 as CGFloat)]
    } else {
        msg_class![env; UIColor colorWithWhite:(0.1 as CGFloat) alpha:(1.0 as CGFloat)]
    };
    () = msg![env; bar setBackgroundColor:color];
}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation UIToolbar: UIView

+ (id)allocWithZone:(NSZonePtr)_zone {
    let host_object = Box::<UIBarHostObject>::default();
    env.objc.alloc_object(this, host_object, &mut env.mem)
}

- (id)initWithFrame:(CGRect)frame {
    let this: id = msg_super![env; this initWithFrame:frame];
    set_bar_color(env, this, UIBarStyleDefault, nil);
    this
}

- (id)initWithCoder:(id)coder {
    let this: id = msg_super![env; this initWithCoder:coder];

    let key = get_static_str(env, "UIBarStyle");
    let style: NSInteger = msg![env; coder decodeIntegerForKey:key];
    let key = get_static_str(env, "UITintColor");
    let tint_color: id = msg![env; coder decodeObjectForKey:key];
    set_bar_color(env, this, style, tint_color);

    let key = get_static_str(env, "UIItems");
    let items: id = msg![env; coder decodeObjectForKey:key];
    () = msg![env; this setItems:items];

    this
}

- (())dealloc {
    let items = env.objc.borrow::<UIBarHostObject>(this).items;
    release(env, items);
    msg_super![env; this dealloc]
}

- (id)items {
    env.objc.borrow::<UIBarHostObject>(this).items
}
- (())setItems:(id)items { // NSArray*
    let items: id = msg![env; items copy];
    let host_object = env.objc.borrow_mut::<UIBarHostObject>(this);
    let old_items = std::mem::replace(&mut host_object.items, items);
    release(env, old_items);
    lay_out_items(env, this);
}
- (())setItems:(id)items animated:(bool)_animated {
    msg![env; this setItems:items]
}

- (())setBarStyle:(UIBarStyle)style {
    set_bar_color(env, this, style, nil);
}
- (())setTintColor:(id)color { // UIColor*
    set_bar_color(env, this, UIBarStyleDefault, color);
}
- (())setTranslucent:(bool)translucent {
    todo_objc_setter!(this, translucent);
}

- (())_touchHLE_barButtonTapped:(id)button {
    bar_button_tapped(env, this, button);
}

@end

@implementation UINavigationBar: UIView

+ (id)allocWithZone:(NSZonePtr)_zone {
    let host_object = Box::<UIBarHostObject>::default();
    env.objc.alloc_object(this, host_object, &mut env.mem)
}

- (id)initWithFrame:(CGRect)frame {
    let this: id = msg_super![env; this initWithFrame:frame];
    set_bar_color(env, this, UIBarStyleDefault, nil);
    this
}

- (id)initWithCoder:(id)coder {
    let this: id = msg_super![env; this initWithCoder:coder];

    let key = get_static_str(env, "UIBarStyle");
    let style: NSInteger = msg![env; coder decodeIntegerForKey:key];
    let key = get_static_str(env, "UITintColor");
    let tint_color: id = msg![env; coder decodeObjectForKey:key];
    set_bar_color(env, this, style, tint_color);

    let key = get_static_str(env, "UIItems");
    let items: id = msg![env; coder decodeObjectForKey:key];
    () = msg![env; this setItems:items];

    this
}

- (())dealloc {
    let items = env.objc.borrow::<UIBarHostObject>(this).items;
    release(env, items);
    msg_super![env; this dealloc]
}

- (id)items {
    env.objc.borrow::<UIBarHostObject>(this).items
}
- (())setItems:(id)items { // NSArray*
    let items: id = msg![env; items copy];
    let host_object = env.objc.borrow_mut::<UIBarHostObject>(this);
    let old_items = std::mem::replace(&mut host_object.items, items);
    release(env, old_items);
    lay_out_navigation_bar(env, this);
}
- (())setItems:(id)items animated:(bool)_animated {
    msg![env; this setItems:items]
}
- (())pushNavigationItem:(id)item animated:(bool)_animated {
    let old_items = env.objc.borrow::<UIBarHostObject>(this).items;
    let items: id = if old_items == nil {
        msg_class![env; NSArray arrayWithObject:item]
    } else {
        msg![env; old_items arrayByAddingObject:item]
    };
    () = msg![env; this setItems:items];
}
- (id)popNavigationItemAnimated:(bool)_animated {
    let old_items = env.objc.borrow::<UIBarHostObject>(this).items;
    let count: NSUInteger = if old_items == nil { 0 } else { msg![env; old_items count] };
    if count == 0 {
        return nil;
    }
    let popped: id = msg![env; old_items objectAtIndex:(count - 1)];
    let popped = retain(env, popped);
    let remaining: id = msg_class![env; NSMutableArray arrayWithArray:old_items];
    () = msg![env; remaining removeLastObject];
    () = msg![env; this setItems:remaining];
    autorelease(env, popped)
}
- (id)topItem {
    let items = env.objc.borrow::<UIBarHostObject>(this).items;
    let count: NSUInteger = if items == nil { 0 } else { msg![env; items count] };
    if count == 0 {
        nil
    } else {
        msg![env; items objectAtIndex:(count - 1)]
    }
}

- (())setDelegate:(id)_delegate {}
- (())setBarStyle:(UIBarStyle)style {
    set_bar_color(env, this, style, nil);
}
- (())setTintColor:(id)color { // UIColor*
    set_bar_color(env, this, UIBarStyleDefault, color);
}
- (())setTranslucent:(bool)translucent {
    todo_objc_setter!(this, translucent);
}

- (())_touchHLE_barButtonTapped:(id)button {
    bar_button_tapped(env, this, button);
}

@end

@implementation UIBarButtonItem: NSObject

+ (id)allocWithZone:(NSZonePtr)_zone {
    let host_object = Box::<UIBarButtonItemHostObject>::default();
    env.objc.alloc_object(this, host_object, &mut env.mem)
}

- (id)initWithCoder:(id)coder {
    let key = get_static_str(env, "UITitle");
    let title: id = msg![env; coder decodeObjectForKey:key];
    let key = get_static_str(env, "UIImage");
    let image: id = msg![env; coder decodeObjectForKey:key];
    let key = get_static_str(env, "UICustomView");
    let custom_view: id = msg![env; coder decodeObjectForKey:key];
    let key = get_static_str(env, "UIIsSystemItem");
    let is_system_item: bool = msg![env; coder decodeBoolForKey:key];
    let key = get_static_str(env, "UISystemItem");
    let system_item: NSInteger = msg![env; coder decodeIntegerForKey:key];
    let key = get_static_str(env, "UIStyle");
    let style: NSInteger = msg![env; coder decodeIntegerForKey:key];
    let key = get_static_str(env, "UIWidth");
    let width: f32 = msg![env; coder decodeFloatForKey:key];
    let key = get_static_str(env, "UIEnabled");
    let has_enabled: bool = msg![env; coder containsValueForKey:key];
    let enabled: bool = !has_enabled || msg![env; coder decodeBoolForKey:key];

    retain(env, title);
    retain(env, image);
    retain(env, custom_view);
    *env.objc.borrow_mut(this) = UIBarButtonItemHostObject {
        title,
        image,
        custom_view,
        system_item: is_system_item.then_some(system_item),
        style,
        width,
        enabled,
        ..Default::default()
    };
    this
}
- (id)initWithTitle:(id)title // NSString*
              style:(UIBarButtonItemStyle)style
             target:(id)target
             action:(SEL)action {
    retain(env, title);
    *env.objc.borrow_mut(this) = UIBarButtonItemHostObject {
        title,
        style,
        target,
        action: Some(action),
        ..Default::default()
    };
    this
}
- (id)initWithImage:(id)image // UIImage*
              style:(UIBarButtonItemStyle)style
             target:(id)target
             action:(SEL)action {
    retain(env, image);
    *env.objc.borrow_mut(this) = UIBarButtonItemHostObject {
        image,
        style,
        target,
        action: Some(action),
        ..Default::default()
    };
    this
}
- (id)initWithBarButtonSystemItem:(UIBarButtonSystemItem)system_item
                           target:(id)target
                           action:(SEL)action {
    *env.objc.borrow_mut(this) = UIBarButtonItemHostObject {
        system_item: Some(system_item),
        target,
        action: Some(action),
        ..Default::default()
    };
    this
}
- (id)initWithCustomView:(id)view { // UIView*
    retain(env, view);
    *env.objc.borrow_mut(this) = UIBarButtonItemHostObject {
        custom_view: view,
        ..Default::default()
    };
    this
}

- (())dealloc {
    let &UIBarButtonItemHostObject {
        title,
        image,
        custom_view,
        tint_color,
        ..
    } = env.objc.borrow(this);
    release(env, title);
    release(env, image);
    release(env, custom_view);
    release(env, tint_color);
    env.objc.dealloc_object(this, &mut env.mem)
}

- (bool)isEnabled {
    env.objc.borrow::<UIBarButtonItemHostObject>(this).enabled
}
- (())setEnabled:(bool)enabled {
    let host_object = env.objc.borrow_mut::<UIBarButtonItemHostObject>(this);
    host_object.enabled = enabled;
    let button = host_object.button;
    if button != nil {
        () = msg![env; button setEnabled:enabled];
    }
}
- (id)title {
    env.objc.borrow::<UIBarButtonItemHostObject>(this).title
}
- (())setTitle:(id)title { // NSString*
    let title: id = msg![env; title copy];
    let host_object = env.objc.borrow_mut::<UIBarButtonItemHostObject>(this);
    let old_title = std::mem::replace(&mut host_object.title, title);
    let button = host_object.button;
    release(env, old_title);
    if button != nil {
        () = msg![env; button setTitle:title forState:UIControlStateNormal];
    }
}
- (id)target {
    env.objc.borrow::<UIBarButtonItemHostObject>(this).target
}
- (())setTarget:(id)target {
    env.objc.borrow_mut::<UIBarButtonItemHostObject>(this).target = target;
}
- (())setAction:(SEL)action {
    env.objc.borrow_mut::<UIBarButtonItemHostObject>(this).action = Some(action);
}
// Private method that connections in a NIB file use.
- (())addTarget:(id)target
         action:(SEL)action
forControlEvents:(NSUInteger)_events {
    let host_object = env.objc.borrow_mut::<UIBarButtonItemHostObject>(this);
    host_object.target = target;
    host_object.action = Some(action);
}
- (())setStyle:(UIBarButtonItemStyle)style {
    env.objc.borrow_mut::<UIBarButtonItemHostObject>(this).style = style;
}
- (())setWidth:(CGFloat)width {
    env.objc.borrow_mut::<UIBarButtonItemHostObject>(this).width = width;
}
- (())setTintColor:(id)color { // UIColor*
    retain(env, color);
    let host_object = env.objc.borrow_mut::<UIBarButtonItemHostObject>(this);
    let old_color = std::mem::replace(&mut host_object.tint_color, color);
    release(env, old_color);
}

@end

@implementation UINavigationItem: NSObject

+ (id)allocWithZone:(NSZonePtr)_zone {
    let host_object = Box::<UINavigationItemHostObject>::default();
    env.objc.alloc_object(this, host_object, &mut env.mem)
}

- (id)initWithCoder:(id)coder {
    let key = get_static_str(env, "UITitle");
    let title: id = msg![env; coder decodeObjectForKey:key];
    let key = get_static_str(env, "UILeftBarButtonItem");
    let left_bar_button_item: id = msg![env; coder decodeObjectForKey:key];
    let key = get_static_str(env, "UIRightBarButtonItem");
    let right_bar_button_item: id = msg![env; coder decodeObjectForKey:key];

    retain(env, title);
    retain(env, left_bar_button_item);
    retain(env, right_bar_button_item);
    *env.objc.borrow_mut(this) = UINavigationItemHostObject {
        title,
        left_bar_button_item,
        right_bar_button_item,
        navigation_bar: nil,
    };
    this
}
- (id)initWithTitle:(id)title { // NSString*
    () = msg![env; this setTitle:title];
    this
}

- (())dealloc {
    let &UINavigationItemHostObject {
        title,
        left_bar_button_item,
        right_bar_button_item,
        ..
    } = env.objc.borrow(this);
    release(env, title);
    release(env, left_bar_button_item);
    release(env, right_bar_button_item);
    env.objc.dealloc_object(this, &mut env.mem)
}

- (id)title {
    env.objc.borrow::<UINavigationItemHostObject>(this).title
}
- (())setTitle:(id)title { // NSString*
    let title: id = msg![env; title copy];
    let host_object = env.objc.borrow_mut::<UINavigationItemHostObject>(this);
    let old_title = std::mem::replace(&mut host_object.title, title);
    let navigation_bar = host_object.navigation_bar;
    release(env, old_title);
    if navigation_bar != nil {
        lay_out_navigation_bar(env, navigation_bar);
    }
}
- (id)leftBarButtonItem {
    env.objc.borrow::<UINavigationItemHostObject>(this).left_bar_button_item
}
- (())setLeftBarButtonItem:(id)item { // UIBarButtonItem*
    retain(env, item);
    let host_object = env.objc.borrow_mut::<UINavigationItemHostObject>(this);
    let old_item = std::mem::replace(&mut host_object.left_bar_button_item, item);
    let navigation_bar = host_object.navigation_bar;
    if navigation_bar != nil {
        lay_out_navigation_bar(env, navigation_bar);
    }
    release(env, old_item);
}
- (id)rightBarButtonItem {
    env.objc.borrow::<UINavigationItemHostObject>(this).right_bar_button_item
}
- (())setRightBarButtonItem:(id)item { // UIBarButtonItem*
    retain(env, item);
    let host_object = env.objc.borrow_mut::<UINavigationItemHostObject>(this);
    let old_item = std::mem::replace(&mut host_object.right_bar_button_item, item);
    let navigation_bar = host_object.navigation_bar;
    if navigation_bar != nil {
        lay_out_navigation_bar(env, navigation_bar);
    }
    release(env, old_item);
}

@end

};
