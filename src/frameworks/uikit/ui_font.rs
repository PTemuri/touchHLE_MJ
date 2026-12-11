/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `UIFont`.

use super::ui_graphics::UIGraphicsGetCurrentContext;
use crate::font::{Font, TextAlignment, WrapMode};
use crate::frameworks::core_graphics::cg_bitmap_context::CGBitmapContextDrawer;
use crate::frameworks::core_graphics::cg_paint::{self, Coverage};
use crate::frameworks::core_graphics::{CGFloat, CGPoint, CGRect, CGSize};
use crate::frameworks::foundation::ns_string::{from_rust_string, to_rust_string};
use crate::frameworks::foundation::NSInteger;
use crate::objc::{autorelease, id, msg, objc_classes, ClassExports, HostObject};
use crate::Environment;
use std::collections::HashMap;
use std::ops::Range;

#[derive(Default)]
pub(super) struct State {
    fonts: HashMap<FontKind, Font>,
    sans_regular_ja: Option<Font>,
    sans_bold_ja: Option<Font>,
    /// The app's own fonts that have been asked for, by the name asked for
    /// and the file name, with the index of each in `app_fonts`. `None` for
    /// names that are not one of them.
    app_font_names: HashMap<String, Option<usize>>,
    app_fonts: Vec<Font>,
}
impl State {
    fn get_font_by_kind(&mut self, font_kind: FontKind) -> &Font {
        if let FontKind::App(index) = font_kind {
            return &self.app_fonts[index];
        }
        self.fonts
            .entry(font_kind)
            .or_insert_with(|| load_font(font_kind))
    }
}

/// One of the app's own font files, found by its file name or by one of the
/// names in the font, among the files of the app bundle that `UIAppFonts`
/// lists and the one so named.
fn app_font(env: &mut Environment, name: &str) -> Option<FontKind> {
    if let Some(&known) = env.framework_state.uikit.ui_font.app_font_names.get(name) {
        return known.map(FontKind::App);
    }
    let bundle_path = env.bundle.bundle_path().to_owned();
    let mut files: Vec<String> = env
        .bundle
        .app_fonts()
        .iter()
        .map(|file| file.to_string())
        .collect();
    if !files.iter().any(|file| file == name) {
        files.insert(0, name.to_string());
    }
    let mut found = None;
    for file in files {
        let Ok(bytes) = env.fs.read(bundle_path.join(&file)) else {
            continue;
        };
        let Some(font) = Font::from_app_file(bytes) else {
            continue;
        };
        if file == name || font.names().iter().any(|font_name| font_name == name) {
            let state = &mut env.framework_state.uikit.ui_font;
            state.app_fonts.push(font);
            found = Some(state.app_fonts.len() - 1);
            break;
        }
    }
    if found.is_some() {
        log!("Using the app's own font file for font {}.", name);
    }
    env.framework_state
        .uikit
        .ui_font
        .app_font_names
        .insert(name.to_string(), found);
    found.map(FontKind::App)
}

fn load_font(font_kind: FontKind) -> Font {
    match font_kind {
        FontKind::MonoRegular => Font::mono_regular(),
        FontKind::MonoBold => Font::mono_bold(),
        FontKind::MonoBoldItalic => Font::mono_bold_italic(),
        FontKind::MonoItalic => Font::mono_italic(),
        FontKind::SansRegular => Font::sans_regular(),
        FontKind::SansBold => Font::sans_bold(),
        FontKind::SansBoldItalic => Font::sans_bold_italic(),
        FontKind::SansItalic => Font::sans_italic(),
        FontKind::SerifRegular => Font::serif_regular(),
        FontKind::SerifBold => Font::serif_bold(),
        FontKind::SerifBoldItalic => Font::serif_bold_italic(),
        FontKind::SerifItalic => Font::serif_italic(),
        FontKind::App(_) => unreachable!(),
    }
}

pub fn load_font_by_name(font_name: &str) -> Font {
    load_font(get_equivalent_font(font_name).unwrap_or(FontKind::SansRegular))
}

#[derive(Copy, Clone, PartialEq, Eq, Hash)]
enum FontKind {
    MonoRegular,
    MonoBold,
    MonoBoldItalic,
    MonoItalic,
    SansRegular,
    SansBold,
    SansBoldItalic,
    SansItalic,
    SerifRegular,
    SerifBold,
    SerifBoldItalic,
    SerifItalic,
    /// An index into the app's fonts in [State].
    App(usize),
}

struct UIFontHostObject {
    size: CGFloat,
    kind: FontKind,
    name: String,
}
impl HostObject for UIFontHostObject {}

/// Line break mode.
///
/// This is put here for convenience since it's font-related.
/// Apple puts it in its own header, also in UIKit.
pub type UILineBreakMode = NSInteger;
pub const UILineBreakModeWordWrap: UILineBreakMode = 0;
pub const UILineBreakModeCharacterWrap: UILineBreakMode = 1;
#[allow(dead_code)]
pub const UILineBreakModeClip: UILineBreakMode = 2;
#[allow(dead_code)]
pub const UILineBreakModeHeadTruncation: UILineBreakMode = 3;
pub const UILineBreakModeTailTruncation: UILineBreakMode = 4;
#[allow(dead_code)]
pub const UILineBreakModeMiddleTruncation: UILineBreakMode = 5;

/// Text alignment.
///
/// This is put here for convenience since it's font-related.
/// Apple puts it in its own header, also in UIKit.
pub type UITextAlignment = NSInteger;
pub const UITextAlignmentLeft: UITextAlignment = 0;
pub const UITextAlignmentCenter: UITextAlignment = 1;
pub const UITextAlignmentRight: UITextAlignment = 2;

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation UIFont: NSObject

// Values are checked against iPhone 3GS, iOS 4.0.1
+ (CGFloat)labelFontSize {
    17.0
}
+ (CGFloat)buttonFontSize {
    18.0
}
+ (CGFloat)smallSystemFontSize {
    12.0
}
+ (CGFloat)systemFontSize {
    14.0
}

+ (id)systemFontOfSize:(CGFloat)size {
    let host_object = UIFontHostObject {
        size,
        kind: FontKind::SansRegular,
        name: "Helvetica".to_string(),
    };
    let new = env.objc.alloc_object(this, Box::new(host_object), &mut env.mem);
    autorelease(env, new)
}
+ (id)boldSystemFontOfSize:(CGFloat)size {
    let host_object = UIFontHostObject {
        size,
        kind: FontKind::SansBold,
        name: "Helvetica-Bold".to_string(),
    };
    let new = env.objc.alloc_object(this, Box::new(host_object), &mut env.mem);
    autorelease(env, new)
}
+ (id)italicSystemFontOfSize:(CGFloat)size {
    let host_object = UIFontHostObject {
        size,
        kind: FontKind::SansItalic,
        name: "Helvetica-Oblique".to_string(),
    };
    let new = env.objc.alloc_object(this, Box::new(host_object), &mut env.mem);
    autorelease(env, new)
}
+ (id)fontWithName:(id)fontName // NSString*
            size:(CGFloat)fontSize {
    let font_name = to_rust_string(env, fontName).to_string();
    let kind = get_equivalent_font(&font_name)
        .or_else(|| app_font(env, &font_name))
        .unwrap_or_else(|| {
            log!("No replacement found for font {}. Using system font instead.", font_name);
            FontKind::SansRegular
        });
    let host_object = UIFontHostObject {
        kind,
        size: fontSize,
        name: font_name,
    };
    let new = env.objc.alloc_object(this, Box::new(host_object), &mut env.mem);
    autorelease(env, new)
}

- (id)fontWithSize:(CGFloat)size {
    let &UIFontHostObject { kind, ref name, .. } = env.objc.borrow(this);
    let host_object = UIFontHostObject {
        size,
        kind,
        name: name.clone(),
    };
    let class = crate::objc::ObjC::read_isa(this, &env.mem);
    let new = env.objc.alloc_object(class, Box::new(host_object), &mut env.mem);
    autorelease(env, new)
}

- (CGFloat)pointSize {
    env.objc.borrow::<UIFontHostObject>(this).size
}

- (id)fontName {
    let name = env.objc.borrow::<UIFontHostObject>(this).name.clone();
    let name = from_rust_string(env, name);
    autorelease(env, name)
}

- (CGFloat)ascender {
    let host_object = env.objc.borrow::<UIFontHostObject>(this);
    let font = env.framework_state.uikit.ui_font.get_font_by_kind(host_object.kind);
    font.ascent(host_object.size)
}
- (CGFloat)descender {
    let host_object = env.objc.borrow::<UIFontHostObject>(this);
    let font = env.framework_state.uikit.ui_font.get_font_by_kind(host_object.kind);
    font.descent(host_object.size)
}
- (CGFloat)leading {
    let host_object = env.objc.borrow::<UIFontHostObject>(this);
    let font = env.framework_state.uikit.ui_font.get_font_by_kind(host_object.kind);
    font.line_gap(host_object.size)
}

- (CGFloat)lineHeight {
    // This is calculated based on the documentation:
    // https://developer.apple.com/library/archive/documentation/TextFonts/Conceptual/CocoaTextArchitecture/FontHandling/FontHandling.html
    let ascender: CGFloat = msg![env; this ascender];
    let descender: CGFloat = msg![env; this descender];
    let leading: CGFloat = msg![env; this leading];
    assert!(descender <= 0.0);
    ascender + leading - descender
}

@end

};

fn convert_line_break_mode(ui_mode: UILineBreakMode) -> WrapMode {
    match ui_mode {
        UILineBreakModeWordWrap => WrapMode::Word,
        UILineBreakModeCharacterWrap => WrapMode::Char,
        // TODO: support this properly; fake support is so that UILabel works,
        // which has this as its default line break mode
        UILineBreakModeTailTruncation => WrapMode::Word,
        _ => unimplemented!("TODO: line break mode {}", ui_mode),
    }
}

#[rustfmt::skip]
fn get_font<'a>(state: &'a mut State, kind: FontKind, text: &str) -> &'a Font {
    // The default fonts (see font.rs) are the Liberation family, which are a
    // good substitute for Helvetica, the iPhone OS system font. Unfortunately,
    // there is no CJK support in these fonts. To support Super Monkey Ball in
    // Japanese, let's fall back to Noto Sans JP when necessary.
    // FIXME: This heuristic is incomplete and a proper font fallback system
    // should be used instead.
    for c in text.chars() {
        let c = c as u32;
        if (0x3000..=0x30FF).contains(&c) || // JA punctuation, kana
           (0xFF00..=0xFFEF).contains(&c) || // full-width/half-width chars
           (0x4e00..=0x9FA0).contains(&c) || // various kanji
           (0x3400..=0x4DBF).contains(&c) { // more kanji
            match kind {
                // CJK has no italic equivalent
                FontKind::MonoRegular | FontKind::MonoItalic | FontKind::SansRegular | FontKind::SansItalic | FontKind::SerifRegular | FontKind::SerifItalic | FontKind::App(_) => {
                    if state.sans_regular_ja.is_none() {
                        state.sans_regular_ja = Some(Font::sans_regular_ja());
                    }
                    return state.sans_regular_ja.as_ref().unwrap();
                },
                FontKind::MonoBold | FontKind::MonoBoldItalic | FontKind::SansBold | FontKind::SansBoldItalic | FontKind::SerifBold | FontKind::SerifBoldItalic => {
                    if state.sans_bold_ja.is_none() {
                        state.sans_bold_ja = Some(Font::sans_bold_ja());
                    }
                    return state.sans_bold_ja.as_ref().unwrap();
                },
            }
        }
    }

    state.get_font_by_kind(kind)
}

/// Called by the `sizeWithFont:` method family on `NSString`.
pub fn size_with_font(
    env: &mut Environment,
    font: id,
    text: &str,
    constrained: Option<(CGSize, UILineBreakMode)>,
) -> CGSize {
    let host_object = env.objc.borrow::<UIFontHostObject>(font);

    let font = get_font(
        &mut env.framework_state.uikit.ui_font,
        host_object.kind,
        text,
    );

    let wrap = constrained.map(|(size, ui_mode)| (size.width, convert_line_break_mode(ui_mode)));

    let (width, height) = font.calculate_text_size(host_object.size, text, wrap);

    CGSize { width, height }
}

/// Determine how the text lines will be rendered given a constraint
pub fn break_lines_with_font<'a>(
    env: &mut Environment,
    font: id,
    text: &'a str,
    constrained: Option<(CGSize, UILineBreakMode)>,
) -> Vec<(f32, &'a str)> {
    let host_object = env.objc.borrow::<UIFontHostObject>(font);

    let font = get_font(
        &mut env.framework_state.uikit.ui_font,
        host_object.kind,
        text,
    );

    let wrap = constrained.map(|(size, ui_mode)| (size.width, convert_line_break_mode(ui_mode)));

    font.break_lines(host_object.size, text, wrap)
}

#[inline(always)]
pub fn draw_font_glyph(
    drawer: &mut CGBitmapContextDrawer,
    raster_glyph: crate::font::RasterGlyph,
    fill_color: (f32, f32, f32, f32),
    clip_x: Option<Range<f32>>,
    clip_y: Option<Range<f32>>,
) {
    if !drawer.fills_text() {
        return;
    }
    let mut pixels = Vec::new();
    glyph_pixels(drawer, raster_glyph, clip_x, clip_y, |coords, coverage| {
        pixels.push((coords, coverage))
    });
    for (coords, coverage) in pixels {
        let (r, g, b, a) = fill_color;
        let (r, g, b, a) = (r * coverage, g * coverage, b * coverage, a * coverage);
        drawer.put_pixel(coords, (r, g, b, a), /* blend: */ true);
    }
}

/// Whether text drawn now needs [draw_text_shape]: it is stroked or casts a
/// shadow.
fn text_needs_shape(drawer: &CGBitmapContextDrawer) -> bool {
    drawer.strokes_text() || drawer.shadow().is_some()
}

/// Add a glyph to the shape of a piece of text.
fn add_glyph_to_shape(
    drawer: &CGBitmapContextDrawer,
    raster_glyph: crate::font::RasterGlyph,
    clip_x: Option<Range<f32>>,
    clip_y: Option<Range<f32>>,
    shape: &mut Coverage,
) {
    glyph_pixels(drawer, raster_glyph, clip_x, clip_y, |(x, y), coverage| {
        shape.add(x, y, coverage)
    });
}

/// Paint text whose glyphs were added to `shape`: its shadow, its fill and
/// the stroke of its outline, as the drawing mode says.
fn draw_text_shape(drawer: &mut CGBitmapContextDrawer, shape: &Coverage) {
    let outline = drawer
        .strokes_text()
        .then(|| cg_paint::outline(shape, drawer.device_line_width()));
    let fill = drawer.fills_text().then(|| (shape, drawer.fill_color()));
    let stroke = outline
        .as_ref()
        .map(|outline| (outline, drawer.stroke_color()));
    let shadow = drawer.shadow();
    cg_paint::paint(drawer, fill, stroke, shadow);
}

/// The pixels a glyph covers, with how much it covers each.
fn glyph_pixels(
    drawer: &CGBitmapContextDrawer,
    raster_glyph: crate::font::RasterGlyph,
    clip_x: Option<Range<f32>>,
    clip_y: Option<Range<f32>>,
    mut each: impl FnMut((i32, i32), f32),
) {
    let mut glyph_rect = {
        let (x, y) = raster_glyph.origin();
        let (width, height) = raster_glyph.dimensions();
        CGRect {
            origin: CGPoint { x, y },
            size: CGSize {
                width: width as f32,
                height: height as f32,
            },
        }
    };
    // The code in font.rs won't and can't clip glyphs hanging over the right
    // and bottom sides of the rect, so it has to be done here. Bear in mind
    // that this must not incorrectly affect the texture co-ordinates, otherwise
    // the glyphs become squashed instead.
    // Note that there isn't clipping for the other sides currently because it
    // doesn't seem to be needed.
    if let Some(clip_x) = clip_x {
        if glyph_rect.origin.x >= clip_x.end {
            return;
        }
        if glyph_rect.origin.x + glyph_rect.size.width > clip_x.end {
            glyph_rect.size.width = clip_x.end - glyph_rect.origin.x;
        }
    }
    if let Some(clip_y) = clip_y {
        if glyph_rect.origin.y >= clip_y.end {
            return;
        }
        if glyph_rect.origin.y + glyph_rect.size.height > clip_y.end {
            glyph_rect.size.height = clip_y.end - glyph_rect.origin.y;
        }
    }

    for ((x, y), (tex_x, tex_y)) in drawer.iter_transformed_pixels(glyph_rect) {
        // TODO: bilinear sampling
        let coverage = raster_glyph.pixel_at((
            (tex_x * glyph_rect.size.width - 0.5).round() as i32,
            (tex_y * glyph_rect.size.height - 0.5).round() as i32,
        ));
        each((x, y), coverage);
    }
}

/// Called by the `drawAtPoint:` method family on `NSString`.
pub fn draw_at_point(
    env: &mut Environment,
    font: id,
    text: &str,
    point: CGPoint,
    width_and_line_break_mode: Option<(CGFloat, UILineBreakMode)>,
) -> CGSize {
    let context = UIGraphicsGetCurrentContext(env);

    let host_object = env.objc.borrow::<UIFontHostObject>(font);

    let font = get_font(
        &mut env.framework_state.uikit.ui_font,
        host_object.kind,
        text,
    );

    let width_and_line_break_mode =
        width_and_line_break_mode.map(|(width, ui_mode)| (width, convert_line_break_mode(ui_mode)));
    let clip_x = width_and_line_break_mode.map(|(width, _)| point.x..(point.x + width));
    let (width, height) =
        font.calculate_text_size(host_object.size, text, width_and_line_break_mode);

    let mut drawer = CGBitmapContextDrawer::new(&env.objc, &mut env.mem, context);
    let fill_color = drawer.rgb_fill_color();

    if text_needs_shape(&drawer) {
        let mut shape = Coverage::new(drawer.width() as usize, drawer.height() as usize);
        font.draw(
            host_object.size,
            text,
            (point.x, point.y),
            width_and_line_break_mode,
            TextAlignment::Left,
            |raster_glyph| {
                add_glyph_to_shape(&drawer, raster_glyph, clip_x.clone(), None, &mut shape)
            },
        );
        draw_text_shape(&mut drawer, &shape);
        return CGSize { width, height };
    }

    font.draw(
        host_object.size,
        text,
        (point.x, point.y),
        width_and_line_break_mode,
        TextAlignment::Left,
        |raster_glyph| {
            draw_font_glyph(
                &mut drawer,
                raster_glyph,
                fill_color,
                clip_x.clone(),
                /* clip_y: */ None,
            )
        },
    );

    CGSize { width, height }
}

/// Called by the `drawInRect:` method family on `NSString`.
pub fn draw_in_rect(
    env: &mut Environment,
    font: id,
    text: &str,
    rect: CGRect,
    line_break_mode: UILineBreakMode,
    alignment: UITextAlignment,
) -> CGSize {
    let context = UIGraphicsGetCurrentContext(env);

    let text_size = size_with_font(env, font, text, Some((rect.size, line_break_mode)));

    let host_object = env.objc.borrow::<UIFontHostObject>(font);

    let font = get_font(
        &mut env.framework_state.uikit.ui_font,
        host_object.kind,
        text,
    );

    let mut drawer = CGBitmapContextDrawer::new(&env.objc, &mut env.mem, context);
    let fill_color = drawer.rgb_fill_color();

    let (origin_x_offset, alignment) = match alignment {
        UITextAlignmentLeft => (0.0, TextAlignment::Left),
        UITextAlignmentCenter => (rect.size.width / 2.0, TextAlignment::Center),
        UITextAlignmentRight => (rect.size.width, TextAlignment::Right),
        _ => unimplemented!(),
    };

    let clip_x = rect.origin.x..(rect.origin.x + rect.size.width);
    let clip_y = rect.origin.y..(rect.origin.y + rect.size.height);
    let wrap = Some((rect.size.width, convert_line_break_mode(line_break_mode)));
    let origin = (rect.origin.x + origin_x_offset, rect.origin.y);
    if text_needs_shape(&drawer) {
        let mut shape = Coverage::new(drawer.width() as usize, drawer.height() as usize);
        font.draw(
            host_object.size,
            text,
            origin,
            wrap,
            alignment,
            |raster_glyph| {
                add_glyph_to_shape(
                    &drawer,
                    raster_glyph,
                    Some(clip_x.clone()),
                    Some(clip_y.clone()),
                    &mut shape,
                )
            },
        );
        draw_text_shape(&mut drawer, &shape);
        return text_size;
    }

    font.draw(
        host_object.size,
        text,
        origin,
        wrap,
        alignment,
        |raster_glyph| {
            draw_font_glyph(
                &mut drawer,
                raster_glyph,
                fill_color,
                /* clip_x: */ Some(rect.origin.x..(rect.origin.x + rect.size.width)),
                /* clip_y: */ Some(rect.origin.y..(rect.origin.y + rect.size.height)),
            )
        },
    );

    text_size
}

fn get_equivalent_font(system_font: &str) -> Option<FontKind> {
    // Maps every font found in every font family in an iOS 2 Simulator
    match system_font {
        // Font Family: Courier
        "Courier" => None,
        "Courier-BoldOblique" => None,
        "Courier-Oblique" => None,
        "Courier-Bold" => None,
        // Font Family: AppleGothic
        "AppleGothic" => None,
        // Font Family: Arial
        "ArialMT" => Some(FontKind::SansRegular),
        "Arial-BoldMT" => Some(FontKind::SansBold),
        "Arial-BoldItalicMT" => Some(FontKind::SansBoldItalic),
        "Arial-ItalicMT" => Some(FontKind::SansItalic),
        // Font Family: STHeiti TC
        "STHeitiTC-Light" => None,
        "STHeitiTC-Medium" => None,
        // Font Family: Hiragino Kaku Gothic ProN
        "HiraKakuProN-W6" => None,
        "HiraKakuProN-W3" => None,
        // Font Family: Courier New
        "CourierNewPS-BoldMT" => Some(FontKind::MonoRegular),
        "CourierNewPS-ItalicMT" => Some(FontKind::MonoBold),
        "CourierNewPS-BoldItalicMT" => Some(FontKind::MonoBoldItalic),
        "CourierNewPSMT" => Some(FontKind::MonoItalic),
        // Font Family: Zapfino
        "Zapfino" => None,
        // Font Family: Arial Unicode MS
        "ArialUnicodeMS" => None,
        // Font Family: STHeiti SC
        "STHeitiSC-Medium" => None,
        "STHeitiSC-Light" => None,
        // Font Family: American Typewriter
        "AmericanTypewriter" => Some(FontKind::MonoRegular),
        "AmericanTypewriter-Bold" => Some(FontKind::MonoBold),
        // Font Family: Helvetica
        "Helvetica-Oblique" => None,
        "Helvetica-BoldOblique" => None,
        "Helvetica" => None,
        "Helvetica-Bold" => None,
        // Font Family: Marker Felt
        "MarkerFelt-Thin" => None,
        // Font Family: Helvetica Neue
        "HelveticaNeue" => None,
        "HelveticaNeue-Bold" => None,
        // Font Family: DB LCD Temp
        "DBLCDTempBlack" => None,
        // Font Family: Verdana
        "Verdana-Bold" => None,
        "Verdana-BoldItalic" => None,
        "Verdana" => None,
        "Verdana-Italic" => None,
        // Font Family: Times New Roman
        "TimesNewRomanPSMT" => Some(FontKind::SerifRegular),
        "TimesNewRomanPS-BoldMT" => Some(FontKind::SerifBold),
        "TimesNewRomanPS-BoldItalicMT" => Some(FontKind::SerifBoldItalic),
        "TimesNewRomanPS-ItalicMT" => Some(FontKind::SerifItalic),
        // Font Family: Georgia
        "Georgia-Bold" => None,
        "Georgia" => None,
        "Georgia-BoldItalic" => None,
        "Georgia-Italic" => None,
        _ => None,
    }
}
