/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `CGGradient.h` and the gradient drawing functions of `CGContext.h`.

use super::cg_color::{self, CGColorRef};
use super::cg_color_space::{kCGColorSpaceGenericGray, CGColorSpaceHostObject, CGColorSpaceRef};
use super::cg_context::CGContextRef;
use super::{cg_bitmap_context, CGFloat, CGPoint};
use crate::dyld::{export_c_func, FunctionExports};
use crate::frameworks::core_foundation::{CFRelease, CFRetain, CFTypeRef};
use crate::frameworks::foundation::NSUInteger;
use crate::mem::{ConstPtr, GuestUSize};
use crate::objc::{id, msg, objc_classes, ClassExports, HostObject};
use crate::Environment;

pub type CGGradientRef = CFTypeRef;

type CGGradientDrawingOptions = u32;
const kCGGradientDrawsBeforeStartLocation: CGGradientDrawingOptions = 1 << 0;
const kCGGradientDrawsAfterEndLocation: CGGradientDrawingOptions = 1 << 1;

type Rgba = (CGFloat, CGFloat, CGFloat, CGFloat);

struct CGGradientHostObject {
    /// Locations from 0 to 1, in order, and their colors.
    stops: Vec<(CGFloat, Rgba)>,
}
impl HostObject for CGGradientHostObject {}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation _touchHLE_CGGradient: NSObject
@end

};

fn new_gradient(env: &mut Environment, mut stops: Vec<(CGFloat, Rgba)>) -> CGGradientRef {
    stops.sort_by(|a, b| a.0.total_cmp(&b.0));
    let class = env
        .objc
        .get_known_class("_touchHLE_CGGradient", &mut env.mem);
    env.objc.alloc_object(
        class,
        Box::new(CGGradientHostObject { stops }),
        &mut env.mem,
    )
}

/// Without locations, the colors are spread evenly from 0 to 1.
fn location(
    env: &Environment,
    locations: ConstPtr<CGFloat>,
    index: usize,
    count: usize,
) -> CGFloat {
    if locations.is_null() {
        if count <= 1 {
            0.0
        } else {
            index as CGFloat / (count - 1) as CGFloat
        }
    } else {
        env.mem.read(locations + index as GuestUSize)
    }
}

fn CGGradientCreateWithColorComponents(
    env: &mut Environment,
    space: CGColorSpaceRef,
    components: ConstPtr<CGFloat>,
    locations: ConstPtr<CGFloat>,
    count: GuestUSize,
) -> CGGradientRef {
    let gray = env.objc.borrow::<CGColorSpaceHostObject>(space).name == kCGColorSpaceGenericGray;
    let count = count as usize;
    let stops = (0..count)
        .map(|i| {
            let component = |j: usize| {
                env.mem
                    .read(components + (i * if gray { 2 } else { 4 } + j) as GuestUSize)
            };
            let color = if gray {
                (component(0), component(0), component(0), component(1))
            } else {
                (component(0), component(1), component(2), component(3))
            };
            (location(env, locations, i, count), color)
        })
        .collect();
    new_gradient(env, stops)
}

fn CGGradientCreateWithColors(
    env: &mut Environment,
    _space: CGColorSpaceRef,
    colors: id, // CFArrayRef of CGColorRef
    locations: ConstPtr<CGFloat>,
) -> CGGradientRef {
    let count: NSUInteger = msg![env; colors count];
    let count = count as usize;
    let stops = (0..count)
        .map(|i| {
            let index: NSUInteger = i as NSUInteger;
            let color: CGColorRef = msg![env; colors objectAtIndex:index];
            (
                location(env, locations, i, count),
                cg_color::to_rgba(&env.objc, color),
            )
        })
        .collect();
    new_gradient(env, stops)
}

fn CGGradientRetain(env: &mut Environment, gradient: CGGradientRef) -> CGGradientRef {
    if gradient.is_null() {
        gradient
    } else {
        CFRetain(env, gradient)
    }
}

fn CGGradientRelease(env: &mut Environment, gradient: CGGradientRef) {
    if !gradient.is_null() {
        CFRelease(env, gradient);
    }
}

/// The color at position `t` along the gradient, or `None` outside it unless
/// the options extend it.
fn color_at(
    stops: &[(CGFloat, Rgba)],
    t: CGFloat,
    options: CGGradientDrawingOptions,
) -> Option<Rgba> {
    let (first, last) = (stops.first()?, stops.last()?);
    if t < first.0 {
        return (options & kCGGradientDrawsBeforeStartLocation != 0).then_some(first.1);
    }
    if t > last.0 {
        return (options & kCGGradientDrawsAfterEndLocation != 0).then_some(last.1);
    }
    let next = stops.iter().position(|stop| stop.0 >= t).unwrap();
    if next == 0 {
        return Some(stops[0].1);
    }
    let ((t0, c0), (t1, c1)) = (stops[next - 1], stops[next]);
    let f = if t1 > t0 { (t - t0) / (t1 - t0) } else { 1.0 };
    Some((
        c0.0 + (c1.0 - c0.0) * f,
        c0.1 + (c1.1 - c0.1) * f,
        c0.2 + (c1.2 - c0.2) * f,
        c0.3 + (c1.3 - c0.3) * f,
    ))
}

fn stops(env: &Environment, gradient: CGGradientRef) -> Vec<(CGFloat, Rgba)> {
    env.objc
        .borrow::<CGGradientHostObject>(gradient)
        .stops
        .clone()
}

fn CGContextDrawLinearGradient(
    env: &mut Environment,
    context: CGContextRef,
    gradient: CGGradientRef,
    start: CGPoint,
    end: CGPoint,
    options: CGGradientDrawingOptions,
) {
    let stops = stops(env, gradient);
    let (dx, dy) = (end.x - start.x, end.y - start.y);
    let length_squared = dx * dx + dy * dy;
    cg_bitmap_context::fill_with(env, context, |point| {
        let t = if length_squared == 0.0 {
            0.0
        } else {
            ((point.x - start.x) * dx + (point.y - start.y) * dy) / length_squared
        };
        color_at(&stops, t, options)
    });
}

/// Circles with different centers are drawn as if they shared the end
/// circle's center.
fn CGContextDrawRadialGradient(
    env: &mut Environment,
    context: CGContextRef,
    gradient: CGGradientRef,
    _start_center: CGPoint,
    start_radius: CGFloat,
    end_center: CGPoint,
    end_radius: CGFloat,
    options: CGGradientDrawingOptions,
) {
    let stops = stops(env, gradient);
    cg_bitmap_context::fill_with(env, context, |point| {
        let distance = ((point.x - end_center.x).powi(2) + (point.y - end_center.y).powi(2)).sqrt();
        let t = if end_radius == start_radius {
            0.0
        } else {
            (distance - start_radius) / (end_radius - start_radius)
        };
        color_at(&stops, t, options)
    });
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(CGGradientCreateWithColorComponents(_, _, _, _)),
    export_c_func!(CGGradientCreateWithColors(_, _, _)),
    export_c_func!(CGGradientRetain(_)),
    export_c_func!(CGGradientRelease(_)),
    export_c_func!(CGContextDrawLinearGradient(_, _, _, _, _)),
    export_c_func!(CGContextDrawRadialGradient(_, _, _, _, _, _, _)),
];
