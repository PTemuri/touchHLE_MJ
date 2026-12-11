/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Painting a shape with a fill, a stroke and a shadow. A shape is a
//! coverage mask in the pixels of the bitmap, made by rasterizing a path or by
//! drawing text into it.

use super::cg_bitmap_context::CGBitmapContextDrawer;
use super::{CGFloat, CGPoint, CGSize};

/// Coverage from 0 to 1 for each pixel of a bitmap, with the bounds of the
/// pixels that have any.
pub struct Coverage {
    width: usize,
    height: usize,
    values: Vec<f32>,
    /// `(x0, y0, x1, y1)`, ends excluded.
    bounds: Option<(usize, usize, usize, usize)>,
}

impl Coverage {
    pub fn new(width: usize, height: usize) -> Coverage {
        Coverage {
            width,
            height,
            values: vec![0.0; width * height],
            bounds: None,
        }
    }

    pub fn get(&self, x: usize, y: usize) -> f32 {
        self.values[y * self.width + x]
    }

    /// Add coverage to a pixel, as the union of what is there and `value`.
    pub fn add(&mut self, x: i32, y: i32, value: f32) {
        if x < 0 || y < 0 || x as usize >= self.width || y as usize >= self.height || value <= 0.0 {
            return;
        }
        let (x, y) = (x as usize, y as usize);
        let slot = &mut self.values[y * self.width + x];
        let value = value.min(1.0);
        *slot = *slot + value - *slot * value;
        self.bounds = Some(match self.bounds {
            None => (x, y, x + 1, y + 1),
            Some((x0, y0, x1, y1)) => (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1)),
        });
    }

    /// The bounds grown by `margin` pixels on each side, within the bitmap.
    fn grown_bounds(&self, margin: usize) -> Option<(usize, usize, usize, usize)> {
        self.bounds.map(|(x0, y0, x1, y1)| {
            (
                x0.saturating_sub(margin),
                y0.saturating_sub(margin),
                (x1 + margin).min(self.width),
                (y1 + margin).min(self.height),
            )
        })
    }

    /// The coverage of everything within `radius` pixels of the shape.
    pub fn dilated(&self, radius: f32) -> Coverage {
        let mut result = Coverage::new(self.width, self.height);
        let reach = radius.ceil() as i32 + 1;
        let Some((x0, y0, x1, y1)) = self.grown_bounds(reach as usize) else {
            return result;
        };
        let offsets: Vec<(i32, i32, f32)> = (-reach..=reach)
            .flat_map(|dy| (-reach..=reach).map(move |dx| (dx, dy)))
            .filter_map(|(dx, dy)| {
                let weight = (radius + 1.0 - ((dx * dx + dy * dy) as f32).sqrt()).clamp(0.0, 1.0);
                (weight > 0.0).then_some((dx, dy, weight))
            })
            .collect();
        for y in y0..y1 {
            for x in x0..x1 {
                let mut value: f32 = 0.0;
                for &(dx, dy, weight) in &offsets {
                    let (sx, sy) = (x as i32 + dx, y as i32 + dy);
                    if sx < 0 || sy < 0 || sx as usize >= self.width || sy as usize >= self.height {
                        continue;
                    }
                    value = value.max(self.get(sx as usize, sy as usize) * weight);
                    if value >= 1.0 {
                        break;
                    }
                }
                result.add(x as i32, y as i32, value);
            }
        }
        result
    }

    /// The coverage of what is at least `radius` pixels inside the shape.
    pub fn eroded(&self, radius: f32) -> Coverage {
        let mut inverse = Coverage::new(self.width, self.height);
        let reach = radius.ceil() as usize + 1;
        let Some((x0, y0, x1, y1)) = self.grown_bounds(reach) else {
            return inverse;
        };
        for y in y0..y1 {
            for x in x0..x1 {
                inverse.add(x as i32, y as i32, 1.0 - self.get(x, y));
            }
        }
        let grown = inverse.dilated(radius);
        let mut result = Coverage::new(self.width, self.height);
        for y in y0..y1 {
            for x in x0..x1 {
                result.add(x as i32, y as i32, 1.0 - grown.get(x, y));
            }
        }
        result
    }

    /// The shape moved by whole pixels and blurred by about `blur` pixels.
    pub fn shadow(&self, dx: i32, dy: i32, blur: f32) -> Coverage {
        let mut moved = Coverage::new(self.width, self.height);
        let Some((x0, y0, x1, y1)) = self.bounds else {
            return moved;
        };
        for y in y0..y1 {
            for x in x0..x1 {
                moved.add(x as i32 + dx, y as i32 + dy, self.get(x, y));
            }
        }
        let radius = (blur / 2.0).round() as usize;
        if radius == 0 {
            return moved;
        }
        let Some((x0, y0, x1, y1)) = moved.grown_bounds(radius * 3) else {
            return moved;
        };
        let (width, height) = (x1 - x0, y1 - y0);
        let mut values: Vec<f32> = (y0..y1)
            .flat_map(|y| (x0..x1).map(move |x| (x, y)))
            .map(|(x, y)| moved.get(x, y))
            .collect();
        for _ in 0..3 {
            values = box_blur(&values, width, height, radius, true);
            values = box_blur(&values, width, height, radius, false);
        }
        let mut result = Coverage::new(self.width, self.height);
        for y in 0..height {
            for x in 0..width {
                result.add((x0 + x) as i32, (y0 + y) as i32, values[y * width + x]);
            }
        }
        result
    }

    /// Fill polygons, each a closed list of points in pixels, by the nonzero
    /// winding rule or the even-odd rule.
    pub fn fill_polygons(&mut self, polygons: &[Vec<CGPoint>], even_odd: bool) {
        const SAMPLES: usize = 4;
        let edges: Vec<(CGPoint, CGPoint)> = polygons
            .iter()
            .filter(|polygon| polygon.len() >= 3)
            .flat_map(|polygon| {
                polygon
                    .iter()
                    .zip(polygon.iter().cycle().skip(1))
                    .map(|(&a, &b)| (a, b))
            })
            .filter(|(a, b)| a.y != b.y)
            .collect();
        if edges.is_empty() {
            return;
        }
        let top = edges
            .iter()
            .map(|(a, b)| a.y.min(b.y))
            .fold(f32::MAX, f32::min);
        let bottom = edges
            .iter()
            .map(|(a, b)| a.y.max(b.y))
            .fold(f32::MIN, f32::max);
        let first_row = top.floor().max(0.0) as usize;
        let last_row = (bottom.ceil().max(0.0) as usize).min(self.height);
        let mut row = vec![0.0f32; self.width + 1];
        let mut crossings: Vec<(f32, i32)> = Vec::new();
        for y in first_row..last_row {
            row.iter_mut().for_each(|value| *value = 0.0);
            for sample in 0..SAMPLES {
                let sample_y = y as f32 + (sample as f32 + 0.5) / SAMPLES as f32;
                crossings.clear();
                for &(a, b) in &edges {
                    let (low, high, direction) = if a.y < b.y { (a, b, 1) } else { (b, a, -1) };
                    if sample_y < low.y || sample_y >= high.y {
                        continue;
                    }
                    let x = low.x + (sample_y - low.y) / (high.y - low.y) * (high.x - low.x);
                    crossings.push((x, direction));
                }
                crossings.sort_by(|a, b| a.0.total_cmp(&b.0));
                let mut winding = 0;
                for pair in crossings.windows(2) {
                    winding += pair[0].1;
                    let inside = if even_odd {
                        winding % 2 != 0
                    } else {
                        winding != 0
                    };
                    if !inside {
                        continue;
                    }
                    let start = pair[0].0.max(0.0);
                    let end = pair[1].0.min(self.width as f32);
                    if end <= start {
                        continue;
                    }
                    let mut x = start.floor() as usize;
                    while (x as f32) < end && x < self.width {
                        let overlap = end.min(x as f32 + 1.0) - start.max(x as f32);
                        row[x] += overlap / SAMPLES as f32;
                        x += 1;
                    }
                }
            }
            for (x, &value) in row.iter().enumerate().take(self.width) {
                self.add(x as i32, y as i32, value);
            }
        }
    }

    /// Cover everything within `width / 2` pixels of the lines joining each
    /// list of points, with round ends and joins.
    pub fn stroke_polylines(&mut self, polylines: &[Vec<CGPoint>], width: f32) {
        let half = width / 2.0;
        for polyline in polylines {
            let segments: Vec<(CGPoint, CGPoint)> = if polyline.len() == 1 {
                vec![(polyline[0], polyline[0])]
            } else {
                polyline.windows(2).map(|pair| (pair[0], pair[1])).collect()
            };
            for (a, b) in segments {
                let x0 = (a.x.min(b.x) - half - 1.0).floor().max(0.0) as i32;
                let y0 = (a.y.min(b.y) - half - 1.0).floor().max(0.0) as i32;
                let x1 = ((a.x.max(b.x) + half + 1.0).ceil() as i32).min(self.width as i32);
                let y1 = ((a.y.max(b.y) + half + 1.0).ceil() as i32).min(self.height as i32);
                for y in y0..y1 {
                    for x in x0..x1 {
                        let point = CGPoint {
                            x: x as f32 + 0.5,
                            y: y as f32 + 0.5,
                        };
                        let distance = distance_to_segment(point, a, b);
                        self.add(x, y, (half + 0.5 - distance).clamp(0.0, 1.0));
                    }
                }
            }
        }
    }
}

fn distance_to_segment(point: CGPoint, a: CGPoint, b: CGPoint) -> f32 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let length_squared = dx * dx + dy * dy;
    let t = if length_squared == 0.0 {
        0.0
    } else {
        (((point.x - a.x) * dx + (point.y - a.y) * dy) / length_squared).clamp(0.0, 1.0)
    };
    let (nearest_x, nearest_y) = (a.x + t * dx, a.y + t * dy);
    ((point.x - nearest_x).powi(2) + (point.y - nearest_y).powi(2)).sqrt()
}

fn box_blur(values: &[f32], width: usize, height: usize, radius: usize, rows: bool) -> Vec<f32> {
    let mut result = vec![0.0; values.len()];
    let (lines, length) = if rows {
        (height, width)
    } else {
        (width, height)
    };
    let index = |line: usize, position: usize| {
        if rows {
            line * width + position
        } else {
            position * width + line
        }
    };
    let span = (2 * radius + 1) as f32;
    for line in 0..lines {
        let mut sum = 0.0;
        for position in 0..=radius.min(length - 1) {
            sum += values[index(line, position)];
        }
        for position in 0..length {
            result[index(line, position)] = sum / span;
            if position + radius + 1 < length {
                sum += values[index(line, position + radius + 1)];
            }
            if position >= radius {
                sum -= values[index(line, position - radius)];
            }
        }
    }
    result
}

/// A band `width` pixels wide along the edge of a shape, half inside and
/// half outside it, as stroking the outline of text covers.
pub fn outline(shape: &Coverage, width: f32) -> Coverage {
    let radius = width / 2.0;
    let outside = shape.dilated(radius);
    let inside = shape.eroded(radius);
    let mut band = Coverage::new(shape.width, shape.height);
    if let Some((x0, y0, x1, y1)) = outside.bounds {
        for y in y0..y1 {
            for x in x0..x1 {
                band.add(x as i32, y as i32, outside.get(x, y) - inside.get(x, y));
            }
        }
    }
    band
}

/// A color in RGBA, as the context was given it.
pub type Rgba = (CGFloat, CGFloat, CGFloat, CGFloat);

/// A shadow as `CGContextSetShadowWithColor` sets it: offset and blur in the
/// pixels of the bitmap, and the color in RGBA.
#[derive(Clone, Copy, Debug)]
pub struct Shadow {
    pub offset: CGSize,
    pub blur: CGFloat,
    pub color: (CGFloat, CGFloat, CGFloat, CGFloat),
}

/// Paint a shape: its shadow if there is one, then the fill, then the stroke.
/// `fill` is the coverage to fill, and `stroke` the coverage to stroke; the
/// colors are as the context was given them.
pub fn paint(
    drawer: &mut CGBitmapContextDrawer,
    fill: Option<(&Coverage, Rgba)>,
    stroke: Option<(&Coverage, Rgba)>,
    shadow: Option<Shadow>,
) {
    if let Some(shadow) = shadow.filter(|shadow| shadow.color.3 > 0.0) {
        let mut shape = Coverage::new(drawer.width() as usize, drawer.height() as usize);
        for (coverage, _) in fill.iter().chain(stroke.iter()) {
            if let Some((x0, y0, x1, y1)) = coverage.bounds {
                for y in y0..y1 {
                    for x in x0..x1 {
                        shape.add(x as i32, y as i32, coverage.get(x, y));
                    }
                }
            }
        }
        let shadow_coverage = shape.shadow(
            shadow.offset.width.round() as i32,
            -shadow.offset.height.round() as i32,
            shadow.blur,
        );
        paint_coverage(drawer, &shadow_coverage, shadow.color);
    }
    for (coverage, color) in fill.into_iter().chain(stroke) {
        paint_coverage(drawer, coverage, color);
    }
}

fn paint_coverage(
    drawer: &mut CGBitmapContextDrawer,
    coverage: &Coverage,
    color: (CGFloat, CGFloat, CGFloat, CGFloat),
) {
    let Some((x0, y0, x1, y1)) = coverage.bounds else {
        return;
    };
    let (r, g, b, a) = drawer.linear_color(color);
    for y in y0..y1 {
        for x in x0..x1 {
            let value = coverage.get(x, y);
            if value > 0.0 {
                drawer.put_pixel(
                    (x as i32, y as i32),
                    (r * value, g * value, b * value, a * value),
                    /* blend: */ true,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_square() {
        let mut coverage = Coverage::new(8, 8);
        let square = vec![
            CGPoint { x: 2.0, y: 2.0 },
            CGPoint { x: 6.0, y: 2.0 },
            CGPoint { x: 6.0, y: 6.0 },
            CGPoint { x: 2.0, y: 6.0 },
        ];
        coverage.fill_polygons(&[square], false);
        assert_eq!(coverage.get(3, 3), 1.0);
        assert_eq!(coverage.get(1, 3), 0.0);
        assert_eq!(coverage.get(6, 3), 0.0);
        assert_eq!(coverage.bounds, Some((2, 2, 6, 6)));
    }

    #[test]
    fn fill_half_pixel() {
        let mut coverage = Coverage::new(4, 4);
        let rect = vec![
            CGPoint { x: 1.5, y: 0.0 },
            CGPoint { x: 3.0, y: 0.0 },
            CGPoint { x: 3.0, y: 4.0 },
            CGPoint { x: 1.5, y: 4.0 },
        ];
        coverage.fill_polygons(&[rect], false);
        assert_eq!(coverage.get(1, 2), 0.5);
        assert_eq!(coverage.get(2, 2), 1.0);
    }

    #[test]
    fn stroke_and_outline() {
        let mut line = Coverage::new(10, 10);
        line.stroke_polylines(
            &[vec![CGPoint { x: 1.0, y: 5.0 }, CGPoint { x: 9.0, y: 5.0 }]],
            2.0,
        );
        assert_eq!(line.get(5, 4), 1.0);
        assert_eq!(line.get(5, 7), 0.0);
        let grown = line.dilated(2.0);
        assert!(grown.get(5, 7) > 0.9);
        let shrunk = grown.eroded(2.0);
        assert!(shrunk.get(5, 7) < 0.1);
        assert!(shrunk.get(5, 4) > 0.9);
    }

    #[test]
    fn shadow_moves() {
        let mut dot = Coverage::new(10, 10);
        dot.add(2, 2, 1.0);
        let shadow = dot.shadow(3, 1, 0.0);
        assert_eq!(shadow.get(5, 3), 1.0);
        assert_eq!(shadow.get(2, 2), 0.0);
    }
}
