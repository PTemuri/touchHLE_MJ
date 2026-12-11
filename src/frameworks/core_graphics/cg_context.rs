/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `CGContext.h`

use super::cg_affine_transform::{CGAffineTransform, CGAffineTransformIdentity};
use super::cg_bitmap_context::{
    CGBitmapContextDrawer, CGBitmapContextGetHeight, CGBitmapContextGetWidth,
};
use super::cg_color::CGColorRef;
use super::cg_color_space::{
    kCGColorSpaceModelMonochrome, kCGColorSpaceModelRGB, CGColorSpaceGetModel, CGColorSpaceRef,
};
use super::cg_font::{CGFontHostObject, CGFontRef, CGFontRelease, CGFontRetain, CGGlyph};
use super::cg_geometry::CGPointZero;
use super::cg_image::{self, CGImageRef};
use super::cg_paint::{self, Coverage, Shadow};
use super::cg_path::{CGPathRef, Path};
use super::{cg_bitmap_context, cg_color, CGFloat, CGPoint, CGRect, CGSize};
use crate::dyld::{export_c_func, FunctionExports};
use crate::frameworks::core_foundation::{CFRelease, CFRetain, CFTypeRef};
use crate::frameworks::uikit;
use crate::mem::{ConstPtr, ConstVoidPtr, GuestUSize};
use crate::objc::{objc_classes, ClassExports, HostObject};
use crate::Environment;
use std::rc::Rc;

type CGInterpolationQuality = i32;

pub(super) type CGTextDrawingMode = i32;
pub(super) const kCGTextFill: CGTextDrawingMode = 0;
pub(super) const kCGTextFillStroke: CGTextDrawingMode = 2;
const kCGTextFillStrokeClip: CGTextDrawingMode = 6;
const kCGTextFillClip: CGTextDrawingMode = 4;

pub type CGBlendMode = i32;
pub const kCGBlendModeNormal: CGBlendMode = 0;
pub const kCGBlendModeMultiply: CGBlendMode = 1;
pub const kCGBlendModeScreen: CGBlendMode = 2;
#[allow(unused)]
pub const kCGBlendModeOverlay: CGBlendMode = 3;
pub const kCGBlendModeDarken: CGBlendMode = 4;
pub const kCGBlendModeLighten: CGBlendMode = 5;
pub const kCGBlendModeCopy: CGBlendMode = 17;
pub const kCGBlendModePlusLighter: CGBlendMode = 27;

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

// CGContext seems to be a CFType-based type, but in our implementation those
// are just Objective-C types, so we need a class for it, but its name is not
// visible anywhere.
@implementation _touchHLE_CGContext: NSObject

- (())dealloc {
    let host_obj = env.objc.borrow::<CGContextHostObject>(this);
    let CGContextSubclass::CGBitmapContext(bitmap_data) = host_obj.subclass;
    if bitmap_data.data_is_owned {
        env.mem.free(bitmap_data.data);
    }
    CGFontRelease(env, host_obj.font);

    env.objc.dealloc_object(this, &mut env.mem)
}

@end

};

// TODO: keep more states saved once they are implemented
type ContextState = (
    (CGFloat, CGFloat, CGFloat, CGFloat), // RGB fill color
    CGAffineTransform,                    // transform
    CGFontRef,                            // font
    CGFloat,                              // font size
    CGBlendMode,                          // blend mode
    Option<Rc<ClipMask>>,                 // clip
    (CGFloat, CGFloat, CGFloat, CGFloat), // RGB stroke color
    CGFloat,                              // line width
    Option<Shadow>,                       // shadow
);

/// The clipping area, one coverage value per pixel of the bitmap: 0 is outside
/// and 255 fully inside.
pub(super) struct ClipMask {
    pub(super) coverage: Vec<u8>,
}

pub(super) struct CGContextHostObject {
    pub(super) subclass: CGContextSubclass,
    pub(super) rgb_fill_color: (CGFloat, CGFloat, CGFloat, CGFloat),
    pub(super) font: CGFontRef,
    pub(super) font_size: CGFloat,
    /// Current transform.
    pub(super) transform: CGAffineTransform,
    pub(super) blend_mode: CGBlendMode,
    /// Text transform.
    pub(super) text_transform: Option<CGAffineTransform>,
    pub(super) state_stack: Vec<ContextState>,
    pub(super) clip: Option<Rc<ClipMask>>,
    pub(super) text_drawing_mode: CGTextDrawingMode,
    pub(super) rgb_stroke_color: (CGFloat, CGFloat, CGFloat, CGFloat),
    /// In user space.
    pub(super) line_width: CGFloat,
    pub(super) shadow: Option<Shadow>,
    /// The current path, in the pixels of the bitmap.
    pub(super) path: Path,
}
impl HostObject for CGContextHostObject {}

pub(super) enum CGContextSubclass {
    CGBitmapContext(cg_bitmap_context::CGBitmapContextData),
}

pub type CGContextRef = CFTypeRef;

pub fn CGContextRelease(env: &mut Environment, c: CGContextRef) {
    if !c.is_null() {
        CFRelease(env, c);
    }
}
pub fn CGContextRetain(env: &mut Environment, c: CGContextRef) -> CGContextRef {
    if !c.is_null() {
        CFRetain(env, c)
    } else {
        c
    }
}

fn CGContextSetBlendMode(env: &mut Environment, context: CGContextRef, blend_mode: CGBlendMode) {
    env.objc
        .borrow_mut::<CGContextHostObject>(context)
        .blend_mode = blend_mode;
}

fn CGContextSetFillColorSpace(
    env: &mut Environment,
    _context: CGContextRef,
    space: CGColorSpaceRef,
) {
    let color_model = CGColorSpaceGetModel(env, space);
    assert!(color_model == kCGColorSpaceModelMonochrome || color_model == kCGColorSpaceModelRGB);
    // TODO
}

fn CGContextSetFillColorWithColor(env: &mut Environment, context: CGContextRef, color: CGColorRef) {
    let (r, g, b, a) = cg_color::to_rgba(&env.objc, color);
    CGContextSetRGBFillColor(env, context, r, g, b, a)
}

pub fn CGContextSetRGBFillColor(
    env: &mut Environment,
    context: CGContextRef,
    red: CGFloat,
    green: CGFloat,
    blue: CGFloat,
    alpha: CGFloat,
) {
    let color = (red, green, blue, alpha);
    env.objc
        .borrow_mut::<CGContextHostObject>(context)
        .rgb_fill_color = color;
}

fn CGContextSetGrayFillColor(
    env: &mut Environment,
    context: CGContextRef,
    gray: CGFloat,
    alpha: CGFloat,
) {
    let color = (gray, gray, gray, alpha);
    env.objc
        .borrow_mut::<CGContextHostObject>(context)
        .rgb_fill_color = color;
}

fn CGContextSetGrayStrokeColor(
    env: &mut Environment,
    context: CGContextRef,
    gray: CGFloat,
    alpha: CGFloat,
) {
    CGContextSetRGBStrokeColor(env, context, gray, gray, gray, alpha);
}
fn CGContextSetRGBStrokeColor(
    env: &mut Environment,
    context: CGContextRef,
    r: CGFloat,
    g: CGFloat,
    b: CGFloat,
    a: CGFloat,
) {
    env.objc
        .borrow_mut::<CGContextHostObject>(context)
        .rgb_stroke_color = (r, g, b, a);
}
/// The offset and blur are in the pixels of the bitmap, as Core Graphics
/// takes them, whatever the current transform.
fn CGContextSetShadowWithColor(
    env: &mut Environment,
    context: CGContextRef,
    offset: CGSize,
    blur: CGFloat,
    color: CGColorRef,
) {
    let shadow = (!color.is_null()).then(|| Shadow {
        offset,
        blur,
        color: cg_color::to_rgba(&env.objc, color),
    });
    env.objc.borrow_mut::<CGContextHostObject>(context).shadow = shadow;
}

pub fn CGContextFillRect(env: &mut Environment, context: CGContextRef, rect: CGRect) {
    cg_bitmap_context::fill_rect(env, context, rect, /* clear: */ false);
}

pub fn CGContextClearRect(env: &mut Environment, context: CGContextRef, rect: CGRect) {
    cg_bitmap_context::fill_rect(env, context, rect, /* clear: */ true);
}

fn CGContextClipToRect(env: &mut Environment, context: CGContextRef, rect: CGRect) {
    if rect.origin == CGPointZero
        && rect.size.height == CGBitmapContextGetHeight(env, context) as f32
        && rect.size.width == CGBitmapContextGetWidth(env, context) as f32
        && env
            .objc
            .borrow::<CGContextHostObject>(context)
            .transform
            .is_identity()
    {
        // All good, clipping is not needed!
        return;
    }
    cg_bitmap_context::clip(env, context, rect, |_, _| 255);
}

/// A grayscale mask's value, or an alpha-only one's alpha, gives how much of
/// each pixel later drawing covers.
fn CGContextClipToMask(
    env: &mut Environment,
    context: CGContextRef,
    rect: CGRect,
    mask: CGImageRef,
) {
    let image = cg_image::borrow_image(&env.objc, mask);
    let (width, height) = image.dimensions();
    let samples: Vec<u8> = (0..height as i32)
        .flat_map(|y| (0..width as i32).map(move |x| (x, y)))
        .map(|coords| {
            let (r, _, _, a) = image.get_pixel(coords).unwrap_or((0.0, 0.0, 0.0, 0.0));
            (r * a * 255.0).round() as u8
        })
        .collect();
    cg_bitmap_context::clip(env, context, rect, |x, y| {
        let x = ((width as f32 * x) as usize).min(width as usize - 1);
        // Images are stored top to bottom, the bitmap bottom to top.
        let y = ((height as f32 * (1.0 - y)) as usize).min(height as usize - 1);
        samples[y * width as usize + x]
    });
}

pub fn CGContextConcatCTM(
    env: &mut Environment,
    context: CGContextRef,
    transform: CGAffineTransform,
) {
    log_dbg!("CGContextConcatCTM({:?})", transform);
    let host_obj = env.objc.borrow_mut::<CGContextHostObject>(context);
    host_obj.transform = transform.concat(host_obj.transform);
}
pub fn CGContextGetCTM(env: &mut Environment, context: CGContextRef) -> CGAffineTransform {
    let res = env.objc.borrow::<CGContextHostObject>(context).transform;
    log_dbg!("CGContextGetCTM() => {:?}", res);
    res
}
pub fn CGContextRotateCTM(env: &mut Environment, context: CGContextRef, angle: CGFloat) {
    log_dbg!("CGContextRotateCTM({:?})", angle);
    let host_obj = env.objc.borrow_mut::<CGContextHostObject>(context);
    host_obj.transform = host_obj.transform.rotate(angle);
}
pub fn CGContextScaleCTM(env: &mut Environment, context: CGContextRef, x: CGFloat, y: CGFloat) {
    log_dbg!("CGContextScaleCTM({:?})", (x, y));
    let host_obj = env.objc.borrow_mut::<CGContextHostObject>(context);
    host_obj.transform = host_obj.transform.scale(x, y);
}
pub fn CGContextTranslateCTM(
    env: &mut Environment,
    context: CGContextRef,
    tx: CGFloat,
    ty: CGFloat,
) {
    log_dbg!("CGContextTranslateCTM({:?})", (tx, ty));
    let host_obj = env.objc.borrow_mut::<CGContextHostObject>(context);
    host_obj.transform = host_obj.transform.translate(tx, ty);
}

pub fn CGContextDrawImage(
    env: &mut Environment,
    context: CGContextRef,
    rect: CGRect,
    image: CGImageRef,
) {
    cg_bitmap_context::draw_image(env, context, rect, image);
}

fn CGContextSaveGState(env: &mut Environment, context: CGContextRef) {
    let host_obj = env.objc.borrow_mut::<CGContextHostObject>(context);
    host_obj.state_stack.push((
        host_obj.rgb_fill_color,
        host_obj.transform,
        host_obj.font,
        host_obj.font_size,
        host_obj.blend_mode,
        host_obj.clip.clone(),
        host_obj.rgb_stroke_color,
        host_obj.line_width,
        host_obj.shadow,
    ));
    CGFontRetain(env, env.objc.borrow::<CGContextHostObject>(context).font);
}

fn CGContextRestoreGState(env: &mut Environment, context: CGContextRef) {
    // We need to release _old_ font, there are 2 cases:
    // - font hasn't been set between save/restore -> this release corresponds
    // the font retain from save
    // - font has been set between save/restore -> we need to release old font
    // retained on the set
    CGFontRelease(env, env.objc.borrow::<CGContextHostObject>(context).font);
    let host_obj = env.objc.borrow_mut::<CGContextHostObject>(context);
    let state = host_obj.state_stack.pop().unwrap();
    host_obj.rgb_fill_color = state.0;
    host_obj.transform = state.1;
    host_obj.font = state.2;
    host_obj.font_size = state.3;
    host_obj.blend_mode = state.4;
    host_obj.clip = state.5;
    host_obj.rgb_stroke_color = state.6;
    host_obj.line_width = state.7;
    host_obj.shadow = state.8;
}

fn CGContextSetInterpolationQuality(
    _env: &mut Environment,
    context: CGContextRef,
    quality: CGInterpolationQuality,
) {
    log!(
        "TODO: CGContextSetInterpolationQuality({:?}, {:?})",
        context,
        quality
    );
}
/// Rendering hints. Drawing is the same whatever they are set to.
fn CGContextSetShouldAntialias(_env: &mut Environment, context: CGContextRef, value: bool) {
    log_dbg!(
        "TODO: CGContextSetShouldAntialias({:?}, {})",
        context,
        value
    );
}

fn CGContextSetAllowsFontSmoothing(_env: &mut Environment, context: CGContextRef, value: bool) {
    log_dbg!(
        "TODO: CGContextSetAllowsFontSmoothing({:?}, {})",
        context,
        value
    );
}

fn CGContextSetAllowsFontSubpixelPositioning(
    _env: &mut Environment,
    context: CGContextRef,
    value: bool,
) {
    log_dbg!(
        "TODO: CGContextSetAllowsFontSubpixelPositioning({:?}, {})",
        context,
        value
    );
}

fn CGContextSetShouldSubpixelPositionFonts(
    _env: &mut Environment,
    context: CGContextRef,
    value: bool,
) {
    log_dbg!(
        "TODO: CGContextSetShouldSubpixelPositionFonts({:?}, {})",
        context,
        value
    );
}

fn CGContextSetAllowsFontSubpixelQuantization(
    _env: &mut Environment,
    context: CGContextRef,
    value: bool,
) {
    log_dbg!(
        "TODO: CGContextSetAllowsFontSubpixelQuantization({:?}, {})",
        context,
        value
    );
}

fn CGContextSetShouldSubpixelQuantizeFonts(
    _env: &mut Environment,
    context: CGContextRef,
    value: bool,
) {
    log_dbg!(
        "TODO: CGContextSetShouldSubpixelQuantizeFonts({:?}, {})",
        context,
        value
    );
}

fn CGContextSetAllowsAntialiasing(_env: &mut Environment, context: CGContextRef, allow: bool) {
    log!(
        "TODO: CGContextSetAllowsAntialiasing({:?}, {})",
        context,
        allow
    );
}

fn CGContextSetShouldSmoothFonts(_env: &mut Environment, context: CGContextRef, should: bool) {
    log!(
        "TODO: CGContextSetShouldSmoothFonts({:?}, {})",
        context,
        should
    );
}

fn CGContextSetFont(env: &mut Environment, context: CGContextRef, font: CGFontRef) {
    CGFontRetain(env, font);
    let old_font = env.objc.borrow_mut::<CGContextHostObject>(context).font;
    CGFontRelease(env, old_font);
    env.objc.borrow_mut::<CGContextHostObject>(context).font = font;
}

fn CGContextSetFontSize(env: &mut Environment, context: CGContextRef, size: CGFloat) {
    env.objc
        .borrow_mut::<CGContextHostObject>(context)
        .font_size = size;
}

/// Text is filled in the modes that fill it. Strokes are not drawn, and the
/// clipping modes do not clip.
fn CGContextSetTextDrawingMode(
    env: &mut Environment,
    context: CGContextRef,
    mode: CGTextDrawingMode,
) {
    if !matches!(
        mode,
        kCGTextFill | kCGTextFillStroke | kCGTextFillClip | kCGTextFillStrokeClip
    ) {
        log_dbg!(
            "CGContextSetTextDrawingMode({:?}, {}): text will not be filled",
            context,
            mode
        );
    }
    env.objc
        .borrow_mut::<CGContextHostObject>(context)
        .text_drawing_mode = mode;
}

fn CGContextSetTextMatrix(
    env: &mut Environment,
    context: CGContextRef,
    transform: CGAffineTransform,
) {
    log_dbg!("CGContextSetTextMatrix({:?})", transform);
    env.objc
        .borrow_mut::<CGContextHostObject>(context)
        .text_transform = Some(transform);
}

fn CGContextShowGlyphsAtPoint(
    env: &mut Environment,
    context: CGContextRef,
    x: CGFloat,
    y: CGFloat,
    glyphs: ConstPtr<CGGlyph>,
    count: GuestUSize,
) {
    let mut glyph_ids = Vec::new();
    for i in 0..count {
        let glyph_id = env.mem.read(glyphs + i);
        glyph_ids.push(rusttype::GlyphId(glyph_id));
    }

    let font = env.objc.borrow::<CGContextHostObject>(context).font;
    let font_size = env.objc.borrow::<CGContextHostObject>(context).font_size;
    let text_transform = env
        .objc
        .borrow::<CGContextHostObject>(context)
        .text_transform
        .unwrap_or(CGAffineTransformIdentity);

    let font = &env.objc.borrow::<CGFontHostObject>(font).font;

    let mut drawer = CGBitmapContextDrawer::new(&env.objc, &mut env.mem, context);
    let fill_color = drawer.rgb_fill_color();

    font.draw_glyphs(
        font_size,
        glyph_ids,
        (x, y),
        text_transform,
        |raster_glyph| {
            uikit::ui_font::draw_font_glyph(
                &mut drawer,
                raster_glyph,
                fill_color,
                /* clip_x: */ None,
                /* clip_y: */ None,
            )
        },
    );
}

fn CGContextShowGlyphsAtPositions(
    env: &mut Environment,
    context: CGContextRef,
    glyphs: ConstPtr<CGGlyph>,
    positions: ConstPtr<CGPoint>,
    count: GuestUSize,
) {
    let text_transform = env
        .objc
        .borrow::<CGContextHostObject>(context)
        .text_transform
        .unwrap_or(CGAffineTransformIdentity);
    assert!(text_transform.tx == 0.0 && text_transform.ty == 0.0); // TODO

    for i in 0..count {
        let glyph_ptr = glyphs + i;
        let point = env.mem.read(positions + i);
        let transformed_point = text_transform.apply_to_point(point);
        CGContextShowGlyphsAtPoint(
            env,
            context,
            transformed_point.x,
            transformed_point.y,
            glyph_ptr,
            1,
        );
    }
}

/// Path drawing, strokes, shadows and transparency layers draw nothing yet.
fn CGContextSetStrokeColorWithColor(
    env: &mut Environment,
    context: CGContextRef,
    color: CGColorRef,
) {
    let (r, g, b, a) = cg_color::to_rgba(&env.objc, color);
    CGContextSetRGBStrokeColor(env, context, r, g, b, a);
}

fn CGContextSetStrokeColor(
    env: &mut Environment,
    context: CGContextRef,
    components: ConstPtr<CGFloat>,
) {
    let [r, g, b, a] = [0, 1, 2, 3].map(|i| env.mem.read(components + i));
    CGContextSetRGBStrokeColor(env, context, r, g, b, a);
}

fn CGContextSetStrokeColorSpace(
    _env: &mut Environment,
    context: CGContextRef,
    space: CGColorSpaceRef,
) {
    let _ = space;
    let _ = context;
    log_once!("TODO: CGContextSetStrokeColorSpace draws nothing");
}

fn CGContextSetLineWidth(env: &mut Environment, context: CGContextRef, width: CGFloat) {
    env.objc
        .borrow_mut::<CGContextHostObject>(context)
        .line_width = width;
}

fn path_mut(env: &mut Environment, context: CGContextRef) -> (&mut Path, CGAffineTransform) {
    let host_object = env.objc.borrow_mut::<CGContextHostObject>(context);
    (&mut host_object.path, host_object.transform)
}

fn CGContextBeginPath(env: &mut Environment, context: CGContextRef) {
    *path_mut(env, context).0 = Path::default();
}

fn CGContextClosePath(env: &mut Environment, context: CGContextRef) {
    path_mut(env, context).0.close();
}

fn CGContextMoveToPoint(env: &mut Environment, context: CGContextRef, x: CGFloat, y: CGFloat) {
    let (path, transform) = path_mut(env, context);
    path.move_to(transform.apply_to_point(CGPoint { x, y }));
}

fn CGContextAddLineToPoint(env: &mut Environment, context: CGContextRef, x: CGFloat, y: CGFloat) {
    let (path, transform) = path_mut(env, context);
    path.line_to(transform.apply_to_point(CGPoint { x, y }));
}

fn CGContextAddRect(env: &mut Environment, context: CGContextRef, rect: CGRect) {
    let (path, transform) = path_mut(env, context);
    path.add_rect(rect, &transform);
}

fn CGContextAddEllipseInRect(env: &mut Environment, context: CGContextRef, rect: CGRect) {
    let (path, transform) = path_mut(env, context);
    path.add_ellipse(rect, &transform);
}

fn CGContextAddArc(
    env: &mut Environment,
    context: CGContextRef,
    x: CGFloat,
    y: CGFloat,
    radius: CGFloat,
    start: CGFloat,
    end: CGFloat,
    clockwise: i32,
) {
    let (path, transform) = path_mut(env, context);
    path.add_arc(
        CGPoint { x, y },
        radius,
        start,
        end,
        clockwise != 0,
        &transform,
    );
}

fn CGContextAddArcToPoint(
    env: &mut Environment,
    context: CGContextRef,
    x1: CGFloat,
    y1: CGFloat,
    x2: CGFloat,
    y2: CGFloat,
    radius: CGFloat,
) {
    let (path, transform) = path_mut(env, context);
    path.add_arc_to_point(
        CGPoint { x: x1, y: y1 },
        CGPoint { x: x2, y: y2 },
        radius,
        &transform,
    );
}

fn CGContextAddCurveToPoint(
    env: &mut Environment,
    context: CGContextRef,
    cp1x: CGFloat,
    cp1y: CGFloat,
    cp2x: CGFloat,
    cp2y: CGFloat,
    x: CGFloat,
    y: CGFloat,
) {
    let (path, transform) = path_mut(env, context);
    path.add_curve(
        CGPoint { x: cp1x, y: cp1y },
        CGPoint { x: cp2x, y: cp2y },
        CGPoint { x, y },
        &transform,
    );
}

fn CGContextAddQuadCurveToPoint(
    env: &mut Environment,
    context: CGContextRef,
    cpx: CGFloat,
    cpy: CGFloat,
    x: CGFloat,
    y: CGFloat,
) {
    let (path, transform) = path_mut(env, context);
    path.add_quad_curve(CGPoint { x: cpx, y: cpy }, CGPoint { x, y }, &transform);
}

fn CGContextAddPath(env: &mut Environment, context: CGContextRef, path: CGPathRef) {
    let added = super::cg_path::user_path(env, path);
    let (current, transform) = path_mut(env, context);
    current.append(&added, &transform);
}

const kCGPathFill: i32 = 0;
const kCGPathEOFill: i32 = 1;
const kCGPathStroke: i32 = 2;
const kCGPathFillStroke: i32 = 3;
const kCGPathEOFillStroke: i32 = 4;

/// The width of lines in the pixels of the bitmap.
fn device_line_width(env: &mut Environment, context: CGContextRef) -> CGFloat {
    let host_object = env.objc.borrow::<CGContextHostObject>(context);
    let t = host_object.transform;
    host_object.line_width * (t.a * t.d - t.b * t.c).abs().sqrt()
}

/// Paint the current path, or `path` in the pixels of the bitmap, then forget
/// the current path.
fn draw_path(
    env: &mut Environment,
    context: CGContextRef,
    path: Option<Path>,
    fill: Option<bool>,
    stroke: bool,
) {
    let path = path.unwrap_or_else(|| std::mem::take(path_mut(env, context).0));
    let line_width = device_line_width(env, context);
    let host_object = env.objc.borrow::<CGContextHostObject>(context);
    let (fill_color, stroke_color, shadow) = (
        host_object.rgb_fill_color,
        host_object.rgb_stroke_color,
        host_object.shadow,
    );
    let mut drawer = CGBitmapContextDrawer::new(&env.objc, &mut env.mem, context);
    let (width, height) = (drawer.width() as usize, drawer.height() as usize);
    let filled = fill.map(|even_odd| {
        let mut coverage = Coverage::new(width, height);
        coverage.fill_polygons(&path.polygons(), even_odd);
        coverage
    });
    let stroked = stroke.then(|| {
        let mut coverage = Coverage::new(width, height);
        coverage.stroke_polylines(&path.polylines(), line_width);
        coverage
    });
    cg_paint::paint(
        &mut drawer,
        filled.as_ref().map(|coverage| (coverage, fill_color)),
        stroked.as_ref().map(|coverage| (coverage, stroke_color)),
        shadow,
    );
}

fn CGContextStrokePath(env: &mut Environment, context: CGContextRef) {
    draw_path(env, context, None, None, true);
}

fn CGContextFillPath(env: &mut Environment, context: CGContextRef) {
    draw_path(env, context, None, Some(false), false);
}

fn CGContextEOFillPath(env: &mut Environment, context: CGContextRef) {
    draw_path(env, context, None, Some(true), false);
}

fn CGContextDrawPath(env: &mut Environment, context: CGContextRef, mode: i32) {
    let (fill, stroke) = match mode {
        kCGPathFill => (Some(false), false),
        kCGPathEOFill => (Some(true), false),
        kCGPathStroke => (None, true),
        kCGPathFillStroke => (Some(false), true),
        kCGPathEOFillStroke => (Some(true), true),
        _ => (None, false),
    };
    draw_path(env, context, None, fill, stroke);
}

fn CGContextClip(env: &mut Environment, context: CGContextRef) {
    let path = std::mem::take(path_mut(env, context).0);
    let drawer = CGBitmapContextDrawer::new(&env.objc, &mut env.mem, context);
    let mut coverage = Coverage::new(drawer.width() as usize, drawer.height() as usize);
    coverage.fill_polygons(&path.polygons(), false);
    cg_bitmap_context::clip_to_coverage(env, context, &coverage);
}

fn CGContextStrokeLineSegments(
    env: &mut Environment,
    context: CGContextRef,
    points: ConstPtr<CGPoint>,
    count: GuestUSize,
) {
    let transform = env.objc.borrow::<CGContextHostObject>(context).transform;
    let mut path = Path::default();
    for pair in 0..count / 2 {
        let start: CGPoint = env.mem.read(points + 2 * pair);
        let end: CGPoint = env.mem.read(points + 2 * pair + 1);
        path.move_to(transform.apply_to_point(start));
        path.line_to(transform.apply_to_point(end));
    }
    draw_path(env, context, Some(path), None, true);
}

fn rect_path(env: &mut Environment, context: CGContextRef, rect: CGRect, ellipse: bool) -> Path {
    let transform = env.objc.borrow::<CGContextHostObject>(context).transform;
    let mut path = Path::default();
    if ellipse {
        path.add_ellipse(rect, &transform);
    } else {
        path.add_rect(rect, &transform);
    }
    path
}

fn CGContextStrokeEllipseInRect(env: &mut Environment, context: CGContextRef, rect: CGRect) {
    let path = rect_path(env, context, rect, true);
    draw_path(env, context, Some(path), None, true);
}

fn CGContextFillEllipseInRect(env: &mut Environment, context: CGContextRef, rect: CGRect) {
    let path = rect_path(env, context, rect, true);
    draw_path(env, context, Some(path), Some(false), false);
}

fn CGContextStrokeRect(env: &mut Environment, context: CGContextRef, rect: CGRect) {
    let path = rect_path(env, context, rect, false);
    draw_path(env, context, Some(path), None, true);
}

fn CGContextStrokeRectWithWidth(
    env: &mut Environment,
    context: CGContextRef,
    rect: CGRect,
    width: CGFloat,
) {
    let old = std::mem::replace(
        &mut env
            .objc
            .borrow_mut::<CGContextHostObject>(context)
            .line_width,
        width,
    );
    CGContextStrokeRect(env, context, rect);
    env.objc
        .borrow_mut::<CGContextHostObject>(context)
        .line_width = old;
}

/// The default shadow: black at a third of full opacity.
fn CGContextSetShadow(env: &mut Environment, context: CGContextRef, offset: CGSize, blur: CGFloat) {
    env.objc.borrow_mut::<CGContextHostObject>(context).shadow = Some(Shadow {
        offset,
        blur,
        color: (0.0, 0.0, 0.0, 1.0 / 3.0),
    });
}

fn CGContextBeginTransparencyLayer(
    _env: &mut Environment,
    context: CGContextRef,
    auxiliary_info: ConstVoidPtr,
) {
    let _ = auxiliary_info;
    let _ = context;
    log_once!("TODO: CGContextBeginTransparencyLayer draws nothing");
}

fn CGContextEndTransparencyLayer(_env: &mut Environment, context: CGContextRef) {
    let _ = context;
    log_once!("TODO: CGContextEndTransparencyLayer draws nothing");
}

fn CGContextFlush(_env: &mut Environment, context: CGContextRef) {
    let _ = context;
    log_once!("TODO: CGContextFlush draws nothing");
}

fn CGContextSetFillColor(
    env: &mut Environment,
    context: CGContextRef,
    components: ConstPtr<CGFloat>,
) {
    let [r, g, b, a] = [0, 1, 2, 3].map(|i| env.mem.read(components + i));
    CGContextSetRGBFillColor(env, context, r, g, b, a)
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(CGContextSetStrokeColorWithColor(_, _)),
    export_c_func!(CGContextSetStrokeColor(_, _)),
    export_c_func!(CGContextSetStrokeColorSpace(_, _)),
    export_c_func!(CGContextSetLineWidth(_, _)),
    export_c_func!(CGContextBeginPath(_)),
    export_c_func!(CGContextClosePath(_)),
    export_c_func!(CGContextMoveToPoint(_, _, _)),
    export_c_func!(CGContextAddLineToPoint(_, _, _)),
    export_c_func!(CGContextAddRect(_, _)),
    export_c_func!(CGContextAddEllipseInRect(_, _)),
    export_c_func!(CGContextAddArc(_, _, _, _, _, _, _)),
    export_c_func!(CGContextAddArcToPoint(_, _, _, _, _, _)),
    export_c_func!(CGContextAddPath(_, _)),
    export_c_func!(CGContextStrokePath(_)),
    export_c_func!(CGContextFillPath(_)),
    export_c_func!(CGContextDrawPath(_, _)),
    export_c_func!(CGContextClip(_)),
    export_c_func!(CGContextStrokeLineSegments(_, _, _)),
    export_c_func!(CGContextStrokeEllipseInRect(_, _)),
    export_c_func!(CGContextFillEllipseInRect(_, _)),
    export_c_func!(CGContextAddCurveToPoint(_, _, _, _, _, _, _)),
    export_c_func!(CGContextAddQuadCurveToPoint(_, _, _, _, _)),
    export_c_func!(CGContextEOFillPath(_)),
    export_c_func!(CGContextStrokeRect(_, _)),
    export_c_func!(CGContextStrokeRectWithWidth(_, _, _)),
    export_c_func!(CGContextSetShadow(_, _, _)),
    export_c_func!(CGContextBeginTransparencyLayer(_, _)),
    export_c_func!(CGContextEndTransparencyLayer(_)),
    export_c_func!(CGContextFlush(_)),
    export_c_func!(CGContextSetFillColor(_, _)),
    export_c_func!(CGContextRetain(_)),
    export_c_func!(CGContextRelease(_)),
    export_c_func!(CGContextSetBlendMode(_, _)),
    export_c_func!(CGContextSetFillColorSpace(_, _)),
    export_c_func!(CGContextSetFillColorWithColor(_, _)),
    export_c_func!(CGContextSetRGBFillColor(_, _, _, _, _)),
    export_c_func!(CGContextSetGrayFillColor(_, _, _)),
    export_c_func!(CGContextSetGrayStrokeColor(_, _, _)),
    export_c_func!(CGContextSetRGBStrokeColor(_, _, _, _, _)),
    export_c_func!(CGContextSetShadowWithColor(_, _, _, _)),
    export_c_func!(CGContextFillRect(_, _)),
    export_c_func!(CGContextClearRect(_, _)),
    export_c_func!(CGContextClipToRect(_, _)),
    export_c_func!(CGContextClipToMask(_, _, _)),
    export_c_func!(CGContextConcatCTM(_, _)),
    export_c_func!(CGContextGetCTM(_)),
    export_c_func!(CGContextRotateCTM(_, _)),
    export_c_func!(CGContextScaleCTM(_, _, _)),
    export_c_func!(CGContextTranslateCTM(_, _, _)),
    export_c_func!(CGContextDrawImage(_, _, _)),
    export_c_func!(CGContextSaveGState(_)),
    export_c_func!(CGContextRestoreGState(_)),
    export_c_func!(CGContextSetInterpolationQuality(_, _)),
    export_c_func!(CGContextSetAllowsAntialiasing(_, _)),
    export_c_func!(CGContextSetShouldAntialias(_, _)),
    export_c_func!(CGContextSetAllowsFontSmoothing(_, _)),
    export_c_func!(CGContextSetAllowsFontSubpixelPositioning(_, _)),
    export_c_func!(CGContextSetShouldSubpixelPositionFonts(_, _)),
    export_c_func!(CGContextSetAllowsFontSubpixelQuantization(_, _)),
    export_c_func!(CGContextSetShouldSubpixelQuantizeFonts(_, _)),
    export_c_func!(CGContextSetShouldSmoothFonts(_, _)),
    export_c_func!(CGContextSetFont(_, _)),
    export_c_func!(CGContextSetFontSize(_, _)),
    export_c_func!(CGContextSetTextDrawingMode(_, _)),
    export_c_func!(CGContextSetTextMatrix(_, _)),
    export_c_func!(CGContextShowGlyphsAtPoint(_, _, _, _, _)),
    export_c_func!(CGContextShowGlyphsAtPositions(_, _, _, _)),
];
