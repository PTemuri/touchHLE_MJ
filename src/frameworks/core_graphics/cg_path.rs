/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `CGPath.h`, and the paths that contexts draw. Curves and arcs are kept as
//! the straight lines that approximate them.

use super::cg_affine_transform::{CGAffineTransform, CGAffineTransformIdentity};
use super::cg_geometry::CGRectNull;
use super::{CGFloat, CGPoint, CGRect, CGSize};
use crate::dyld::{export_c_func, FunctionExports};
use crate::frameworks::core_foundation::{CFRelease, CFRetain, CFTypeRef};
use crate::mem::{ConstPtr, GuestUSize};
use crate::objc::{objc_classes, ClassExports, HostObject};
use crate::Environment;
use std::f32::consts::PI;

pub type CGPathRef = CFTypeRef;

#[derive(Clone, Default)]
pub struct Path {
    subpaths: Vec<Subpath>,
}

#[derive(Clone)]
struct Subpath {
    points: Vec<CGPoint>,
    closed: bool,
}

/// How many straight lines to draw an arc of `sweep` radians with.
fn arc_steps(radius: CGFloat, sweep: CGFloat, transform: &CGAffineTransform) -> usize {
    let t = transform;
    let scale = (t.a * t.d - t.b * t.c).abs().sqrt().max(0.01);
    let radius = (radius * scale).max(0.5);
    ((sweep.abs() * radius.sqrt() * 2.0).ceil() as usize).clamp(2, 512)
}

impl Path {
    pub fn is_empty(&self) -> bool {
        self.subpaths.is_empty()
    }

    fn current_point(&self) -> Option<CGPoint> {
        let last = self.subpaths.last()?;
        if last.closed {
            last.points.first().copied()
        } else {
            last.points.last().copied()
        }
    }

    /// Start a new subpath at `point`, which is already transformed.
    pub fn move_to(&mut self, point: CGPoint) {
        if let Some(last) = self.subpaths.last_mut() {
            if !last.closed && last.points.len() == 1 {
                last.points[0] = point;
                return;
            }
        }
        self.subpaths.push(Subpath {
            points: vec![point],
            closed: false,
        });
    }

    /// Add a line to `point`, which is already transformed.
    pub fn line_to(&mut self, point: CGPoint) {
        match self.subpaths.last_mut() {
            Some(last) if !last.closed => last.points.push(point),
            Some(last) => {
                let start = last.points[0];
                self.subpaths.push(Subpath {
                    points: vec![start, point],
                    closed: false,
                });
            }
            None => self.move_to(point),
        }
    }

    pub fn close(&mut self) {
        if let Some(last) = self.subpaths.last_mut() {
            last.closed = true;
        }
    }

    pub fn add_rect(&mut self, rect: CGRect, transform: &CGAffineTransform) {
        let (x0, y0) = (rect.origin.x, rect.origin.y);
        let (x1, y1) = (x0 + rect.size.width, y0 + rect.size.height);
        self.move_to(transform.apply_to_point(CGPoint { x: x0, y: y0 }));
        for (x, y) in [(x1, y0), (x1, y1), (x0, y1)] {
            self.line_to(transform.apply_to_point(CGPoint { x, y }));
        }
        self.close();
    }

    pub fn add_ellipse(&mut self, rect: CGRect, transform: &CGAffineTransform) {
        let (rx, ry) = (rect.size.width / 2.0, rect.size.height / 2.0);
        let center = CGPoint {
            x: rect.origin.x + rx,
            y: rect.origin.y + ry,
        };
        let steps = arc_steps(rx.abs().max(ry.abs()), 2.0 * PI, transform);
        for step in 0..steps {
            let angle = step as CGFloat / steps as CGFloat * 2.0 * PI;
            let point = transform.apply_to_point(CGPoint {
                x: center.x + rx * angle.cos(),
                y: center.y + ry * angle.sin(),
            });
            if step == 0 {
                self.move_to(point);
            } else {
                self.line_to(point);
            }
        }
        self.close();
    }

    /// An arc around `center` from the angle `start` to `end`, going towards
    /// smaller angles if `clockwise`, joined to the current point by a line.
    pub fn add_arc(
        &mut self,
        center: CGPoint,
        radius: CGFloat,
        start: CGFloat,
        end: CGFloat,
        clockwise: bool,
        transform: &CGAffineTransform,
    ) {
        let mut sweep = end - start;
        if clockwise {
            while sweep > 0.0 {
                sweep -= 2.0 * PI;
            }
        } else {
            while sweep < 0.0 {
                sweep += 2.0 * PI;
            }
        }
        let steps = arc_steps(radius, sweep, transform);
        for step in 0..=steps {
            let angle = start + sweep * step as CGFloat / steps as CGFloat;
            let point = transform.apply_to_point(CGPoint {
                x: center.x + radius * angle.cos(),
                y: center.y + radius * angle.sin(),
            });
            if step == 0 && self.current_point().is_none() {
                self.move_to(point);
            } else {
                self.line_to(point);
            }
        }
    }

    /// An arc of `radius` that touches the line from the current point to
    /// `corner` and the line from `corner` to `end`, as for a rounded corner.
    pub fn add_arc_to_point(
        &mut self,
        corner: CGPoint,
        end: CGPoint,
        radius: CGFloat,
        transform: &CGAffineTransform,
    ) {
        let Some(current) = self.current_point() else {
            self.move_to(transform.apply_to_point(corner));
            return;
        };
        let start = transform.invert().apply_to_point(current);
        let to_start = (start.x - corner.x, start.y - corner.y);
        let to_end = (end.x - corner.x, end.y - corner.y);
        let length_start = (to_start.0.powi(2) + to_start.1.powi(2)).sqrt();
        let length_end = (to_end.0.powi(2) + to_end.1.powi(2)).sqrt();
        let cross = to_start.0 * to_end.1 - to_start.1 * to_end.0;
        if length_start == 0.0 || length_end == 0.0 || cross.abs() < 1e-6 || radius <= 0.0 {
            self.line_to(transform.apply_to_point(corner));
            return;
        }
        let u = (to_start.0 / length_start, to_start.1 / length_start);
        let v = (to_end.0 / length_end, to_end.1 / length_end);
        let half_angle = ((u.0 * v.0 + u.1 * v.1).clamp(-1.0, 1.0).acos()) / 2.0;
        let along = radius / half_angle.tan();
        let tangent_start = CGPoint {
            x: corner.x + u.0 * along,
            y: corner.y + u.1 * along,
        };
        let tangent_end = CGPoint {
            x: corner.x + v.0 * along,
            y: corner.y + v.1 * along,
        };
        let bisector = (u.0 + v.0, u.1 + v.1);
        let bisector_length = (bisector.0.powi(2) + bisector.1.powi(2)).sqrt();
        let to_center = radius / half_angle.sin();
        let center = CGPoint {
            x: corner.x + bisector.0 / bisector_length * to_center,
            y: corner.y + bisector.1 / bisector_length * to_center,
        };
        let start_angle = (tangent_start.y - center.y).atan2(tangent_start.x - center.x);
        let end_angle = (tangent_end.y - center.y).atan2(tangent_end.x - center.x);
        self.line_to(transform.apply_to_point(tangent_start));
        self.add_arc(
            center,
            radius,
            start_angle,
            end_angle,
            cross > 0.0,
            transform,
        );
    }

    pub fn add_curve(
        &mut self,
        control1: CGPoint,
        control2: CGPoint,
        end: CGPoint,
        transform: &CGAffineTransform,
    ) {
        let start = self
            .current_point()
            .map_or(control1, |point| transform.invert().apply_to_point(point));
        if self.current_point().is_none() {
            self.move_to(transform.apply_to_point(start));
        }
        const STEPS: usize = 16;
        for step in 1..=STEPS {
            let t = step as CGFloat / STEPS as CGFloat;
            let s = 1.0 - t;
            let (a, b, c, d) = (s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t);
            self.line_to(transform.apply_to_point(CGPoint {
                x: a * start.x + b * control1.x + c * control2.x + d * end.x,
                y: a * start.y + b * control1.y + c * control2.y + d * end.y,
            }));
        }
    }

    pub fn add_quad_curve(
        &mut self,
        control: CGPoint,
        end: CGPoint,
        transform: &CGAffineTransform,
    ) {
        let start = self
            .current_point()
            .map_or(control, |point| transform.invert().apply_to_point(point));
        let control1 = CGPoint {
            x: start.x + 2.0 / 3.0 * (control.x - start.x),
            y: start.y + 2.0 / 3.0 * (control.y - start.y),
        };
        let control2 = CGPoint {
            x: end.x + 2.0 / 3.0 * (control.x - end.x),
            y: end.y + 2.0 / 3.0 * (control.y - end.y),
        };
        self.add_curve(control1, control2, end, transform);
    }

    /// Add the subpaths of `other`, transformed.
    pub fn append(&mut self, other: &Path, transform: &CGAffineTransform) {
        for subpath in &other.subpaths {
            self.subpaths.push(Subpath {
                points: subpath
                    .points
                    .iter()
                    .map(|&point| transform.apply_to_point(point))
                    .collect(),
                closed: subpath.closed,
            });
        }
    }

    /// The areas to fill: every subpath, closed.
    pub fn polygons(&self) -> Vec<Vec<CGPoint>> {
        self.subpaths
            .iter()
            .map(|subpath| subpath.points.clone())
            .collect()
    }

    /// The lines to stroke: every subpath, back to its start if closed.
    pub fn polylines(&self) -> Vec<Vec<CGPoint>> {
        self.subpaths
            .iter()
            .map(|subpath| {
                let mut points = subpath.points.clone();
                if subpath.closed && points.len() > 1 {
                    points.push(points[0]);
                }
                points
            })
            .collect()
    }

    fn bounding_box(&self) -> CGRect {
        let mut points = self.subpaths.iter().flat_map(|subpath| &subpath.points);
        let Some(&first) = points.next() else {
            return CGRectNull;
        };
        let (mut x0, mut y0, mut x1, mut y1) = (first.x, first.y, first.x, first.y);
        for point in points {
            x0 = x0.min(point.x);
            y0 = y0.min(point.y);
            x1 = x1.max(point.x);
            y1 = y1.max(point.y);
        }
        CGRect {
            origin: CGPoint { x: x0, y: y0 },
            size: CGSize {
                width: x1 - x0,
                height: y1 - y0,
            },
        }
    }
}

struct CGPathHostObject {
    /// In the path's own coordinates.
    path: Path,
}
impl HostObject for CGPathHostObject {}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

// A CFType, which is an Objective-C object here; its name is not visible to
// apps.
@implementation _touchHLE_CGPath: NSObject
@end

};

/// A copy of a `CGPath`'s path, or an empty one for `NULL`.
pub fn user_path(env: &mut Environment, path: CGPathRef) -> Path {
    if path.is_null() {
        return Path::default();
    }
    env.objc.borrow::<CGPathHostObject>(path).path.clone()
}

fn new_path(env: &mut Environment, path: Path) -> CGPathRef {
    let isa = env.objc.get_known_class("_touchHLE_CGPath", &mut env.mem);
    env.objc
        .alloc_object(isa, Box::new(CGPathHostObject { path }), &mut env.mem)
}

fn transform(env: &mut Environment, m: ConstPtr<CGAffineTransform>) -> CGAffineTransform {
    if m.is_null() {
        CGAffineTransformIdentity
    } else {
        env.mem.read(m)
    }
}

fn edit(
    env: &mut Environment,
    path: CGPathRef,
    m: ConstPtr<CGAffineTransform>,
    change: impl FnOnce(&mut Path, &CGAffineTransform),
) {
    if path.is_null() {
        return;
    }
    let transform = transform(env, m);
    change(
        &mut env.objc.borrow_mut::<CGPathHostObject>(path).path,
        &transform,
    );
}

fn CGPathCreateMutable(env: &mut Environment) -> CGPathRef {
    new_path(env, Path::default())
}

fn CGPathCreateCopy(env: &mut Environment, path: CGPathRef) -> CGPathRef {
    let path = user_path(env, path);
    new_path(env, path)
}

fn CGPathCreateMutableCopy(env: &mut Environment, path: CGPathRef) -> CGPathRef {
    CGPathCreateCopy(env, path)
}

fn CGPathRetain(env: &mut Environment, path: CGPathRef) -> CGPathRef {
    if path.is_null() {
        path
    } else {
        CFRetain(env, path)
    }
}

fn CGPathRelease(env: &mut Environment, path: CGPathRef) {
    if !path.is_null() {
        CFRelease(env, path);
    }
}

fn CGPathMoveToPoint(
    env: &mut Environment,
    path: CGPathRef,
    m: ConstPtr<CGAffineTransform>,
    x: CGFloat,
    y: CGFloat,
) {
    edit(env, path, m, |path, t| {
        path.move_to(t.apply_to_point(CGPoint { x, y }))
    });
}

fn CGPathAddLineToPoint(
    env: &mut Environment,
    path: CGPathRef,
    m: ConstPtr<CGAffineTransform>,
    x: CGFloat,
    y: CGFloat,
) {
    edit(env, path, m, |path, t| {
        path.line_to(t.apply_to_point(CGPoint { x, y }))
    });
}

fn CGPathAddLines(
    env: &mut Environment,
    path: CGPathRef,
    m: ConstPtr<CGAffineTransform>,
    points: ConstPtr<CGPoint>,
    count: GuestUSize,
) {
    let points: Vec<CGPoint> = (0..count).map(|i| env.mem.read(points + i)).collect();
    edit(env, path, m, |path, t| {
        for (index, &point) in points.iter().enumerate() {
            if index == 0 {
                path.move_to(t.apply_to_point(point));
            } else {
                path.line_to(t.apply_to_point(point));
            }
        }
    });
}

fn CGPathAddRect(
    env: &mut Environment,
    path: CGPathRef,
    m: ConstPtr<CGAffineTransform>,
    rect: CGRect,
) {
    edit(env, path, m, |path, t| path.add_rect(rect, t));
}

fn CGPathAddEllipseInRect(
    env: &mut Environment,
    path: CGPathRef,
    m: ConstPtr<CGAffineTransform>,
    rect: CGRect,
) {
    edit(env, path, m, |path, t| path.add_ellipse(rect, t));
}

fn CGPathAddArc(
    env: &mut Environment,
    path: CGPathRef,
    m: ConstPtr<CGAffineTransform>,
    x: CGFloat,
    y: CGFloat,
    radius: CGFloat,
    start: CGFloat,
    end: CGFloat,
    clockwise: bool,
) {
    edit(env, path, m, |path, t| {
        path.add_arc(CGPoint { x, y }, radius, start, end, clockwise, t)
    });
}

fn CGPathAddArcToPoint(
    env: &mut Environment,
    path: CGPathRef,
    m: ConstPtr<CGAffineTransform>,
    x1: CGFloat,
    y1: CGFloat,
    x2: CGFloat,
    y2: CGFloat,
    radius: CGFloat,
) {
    edit(env, path, m, |path, t| {
        path.add_arc_to_point(
            CGPoint { x: x1, y: y1 },
            CGPoint { x: x2, y: y2 },
            radius,
            t,
        )
    });
}

fn CGPathAddCurveToPoint(
    env: &mut Environment,
    path: CGPathRef,
    m: ConstPtr<CGAffineTransform>,
    cp1x: CGFloat,
    cp1y: CGFloat,
    cp2x: CGFloat,
    cp2y: CGFloat,
    x: CGFloat,
    y: CGFloat,
) {
    edit(env, path, m, |path, t| {
        path.add_curve(
            CGPoint { x: cp1x, y: cp1y },
            CGPoint { x: cp2x, y: cp2y },
            CGPoint { x, y },
            t,
        )
    });
}

fn CGPathAddQuadCurveToPoint(
    env: &mut Environment,
    path: CGPathRef,
    m: ConstPtr<CGAffineTransform>,
    cpx: CGFloat,
    cpy: CGFloat,
    x: CGFloat,
    y: CGFloat,
) {
    edit(env, path, m, |path, t| {
        path.add_quad_curve(CGPoint { x: cpx, y: cpy }, CGPoint { x, y }, t)
    });
}

fn CGPathAddPath(
    env: &mut Environment,
    path: CGPathRef,
    m: ConstPtr<CGAffineTransform>,
    other: CGPathRef,
) {
    let other = user_path(env, other);
    edit(env, path, m, |path, t| path.append(&other, t));
}

fn CGPathCloseSubpath(env: &mut Environment, path: CGPathRef) {
    edit(env, path, ConstPtr::null(), |path, _| path.close());
}

fn CGPathIsEmpty(env: &mut Environment, path: CGPathRef) -> bool {
    user_path(env, path).is_empty()
}

fn CGPathGetBoundingBox(env: &mut Environment, path: CGPathRef) -> CGRect {
    user_path(env, path).bounding_box()
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(CGPathCreateMutable()),
    export_c_func!(CGPathCreateCopy(_)),
    export_c_func!(CGPathCreateMutableCopy(_)),
    export_c_func!(CGPathRetain(_)),
    export_c_func!(CGPathRelease(_)),
    export_c_func!(CGPathMoveToPoint(_, _, _, _)),
    export_c_func!(CGPathAddLineToPoint(_, _, _, _)),
    export_c_func!(CGPathAddLines(_, _, _, _)),
    export_c_func!(CGPathAddRect(_, _, _)),
    export_c_func!(CGPathAddEllipseInRect(_, _, _)),
    export_c_func!(CGPathAddArc(_, _, _, _, _, _, _, _)),
    export_c_func!(CGPathAddArcToPoint(_, _, _, _, _, _, _)),
    export_c_func!(CGPathAddCurveToPoint(_, _, _, _, _, _, _, _)),
    export_c_func!(CGPathAddQuadCurveToPoint(_, _, _, _, _, _)),
    export_c_func!(CGPathAddPath(_, _, _)),
    export_c_func!(CGPathCloseSubpath(_)),
    export_c_func!(CGPathIsEmpty(_)),
    export_c_func!(CGPathGetBoundingBox(_)),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounded_corner() {
        let mut path = Path::default();
        path.move_to(CGPoint { x: 0.0, y: 0.0 });
        path.add_arc_to_point(
            CGPoint { x: 10.0, y: 0.0 },
            CGPoint { x: 10.0, y: 10.0 },
            4.0,
            &CGAffineTransformIdentity,
        );
        let points = &path.polylines()[0];
        let first = points[1];
        let last = *points.last().unwrap();
        assert!((first.x - 6.0).abs() < 0.01 && first.y.abs() < 0.01);
        assert!((last.x - 10.0).abs() < 0.01 && (last.y - 4.0).abs() < 0.01);
    }

    #[test]
    fn line_after_close_starts_at_the_start() {
        let mut path = Path::default();
        path.add_rect(
            CGRect {
                origin: CGPoint { x: 1.0, y: 1.0 },
                size: CGSize {
                    width: 2.0,
                    height: 2.0,
                },
            },
            &CGAffineTransformIdentity,
        );
        path.line_to(CGPoint { x: 5.0, y: 5.0 });
        let polylines = path.polylines();
        assert_eq!(polylines.len(), 2);
        assert_eq!(polylines[1][0], CGPoint { x: 1.0, y: 1.0 });
    }
}
