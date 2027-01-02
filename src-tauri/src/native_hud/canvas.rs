//! Small software rasterizer for the native HUD: premultiplied BGRA pixels,
//! SDF rounded rectangles and circles, and shaped system-font glyph blitting.

use cosmic_text::{
    Attrs, Buffer, Color as CosmicColor, Ellipsize, EllipsizeHeightLimit, Family, FontSystem, Metrics,
    Shaping, Style, SwashCache, Weight, Wrap,
};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Clone, Copy, Debug, Default)]
pub struct Rgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Rgba {
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }
    pub const fn rgb(r: f32, g: f32, b: f32) -> Self {
        Self { r, g, b, a: 1.0 }
    }
    pub const fn with_a(self, a: f32) -> Self {
        Self { a, ..self }
    }
}

pub fn sstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    if (edge1 - edge0).abs() < 1e-6 {
        return if x >= edge1 { 1.0 } else { 0.0 };
    }
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn rounded_box(px: f32, py: f32, hx: f32, hy: f32, radius: f32) -> f32 {
    let qx = px.abs() - hx + radius;
    let qy = py.abs() - hy + radius;
    let ox = qx.max(0.0);
    let oy = qy.max(0.0);
    (ox * ox + oy * oy).sqrt() + qx.max(qy).min(0.0) - radius
}

pub struct Canvas {
    pub w: usize,
    pub h: usize,
    /// Premultiplied BGRA, 4 bytes per pixel.
    pub px: Vec<u8>,
    /// Optional physical-pixel clip rect (x0, y0, x1, y1).
    pub clip: Option<(i32, i32, i32, i32)>,
}

impl Canvas {
    pub fn new(w: usize, h: usize) -> Self {
        Self {
            w,
            h,
            px: vec![0; w * h * 4],
            clip: None,
        }
    }

    pub fn set_clip_logical(&mut self, rect: Option<(f32, f32, f32, f32)>, scale: f32) {
        self.clip = rect.map(|(x, y, w, h)| {
            (
                (x * scale).floor() as i32,
                (y * scale).floor() as i32,
                ((x + w) * scale).ceil() as i32,
                ((y + h) * scale).ceil() as i32,
            )
        });
    }

    pub fn clear_clip(&mut self) {
        self.clip = None;
    }

    /// Scales every premultiplied pixel by alpha (for a whole-window fade-out).
    pub fn fade(&mut self, alpha: f32) {
        let a = alpha.clamp(0.0, 1.0);
        if a >= 0.999 {
            return;
        }
        for px in self.px.iter_mut() {
            *px = (*px as f32 * a).round() as u8;
        }
    }

    pub fn resize(&mut self, w: usize, h: usize) {
        self.clip = None;
        if self.w != w || self.h != h {
            self.w = w;
            self.h = h;
            self.px = vec![0; w * h * 4];
        } else {
            self.clear();
        }
    }

    pub fn clear(&mut self) {
        self.px.fill(0);
        self.clip = None;
    }

    #[inline]
    pub fn blend(&mut self, x: i32, y: i32, c: Rgba, coverage: f32) {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 {
            return;
        }
        if let Some((x0, y0, x1, y1)) = self.clip {
            if x < x0 || y < y0 || x >= x1 || y >= y1 {
                return;
            }
        }
        let a = (c.a * coverage).clamp(0.0, 1.0);
        if a <= 0.0005 {
            return;
        }
        let idx = ((y as usize) * self.w + (x as usize)) * 4;
        let inv = 1.0 - a;
        let r = c.r.clamp(0.0, 1.0) * a;
        let g = c.g.clamp(0.0, 1.0) * a;
        let b = c.b.clamp(0.0, 1.0) * a;
        self.px[idx] = ((b * 255.0) + self.px[idx] as f32 * inv).min(255.0).round() as u8;
        self.px[idx + 1] =
            ((g * 255.0) + self.px[idx + 1] as f32 * inv).min(255.0).round() as u8;
        self.px[idx + 2] =
            ((r * 255.0) + self.px[idx + 2] as f32 * inv).min(255.0).round() as u8;
        self.px[idx + 3] =
            ((a * 255.0) + self.px[idx + 3] as f32 * inv).min(255.0).round() as u8;
    }

    /// Fills a rounded rectangle with an SDF (logical coordinates are scaled by `scale`).
    pub fn fill_rounded_rect(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        c: Rgba,
        scale: f32,
    ) {
        let x0 = (x * scale).floor().max(0.0) as i32 - 1;
        let y0 = (y * scale).floor().max(0.0) as i32 - 1;
        let x1 = ((x + w) * scale).ceil().min(self.w as f32) as i32 + 1;
        let y1 = ((y + h) * scale).ceil().min(self.h as f32) as i32 + 1;
        let cx = (x + w * 0.5) * scale;
        let cy = (y + h * 0.5) * scale;
        let hx = w * 0.5 * scale;
        let hy = h * 0.5 * scale;
        let r = radius * scale;
        for py in y0.max(0)..y1.min(self.h as i32) {
            for px in x0.max(0)..x1.min(self.w as i32) {
                let dx = px as f32 + 0.5 - cx;
                let dy = py as f32 + 0.5 - cy;
                let d = rounded_box(dx, dy, hx, hy, r.min(hx).min(hy));
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend(px, py, c, cov);
                }
            }
        }
    }

    pub fn stroke_rounded_rect(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        thickness: f32,
        c: Rgba,
        scale: f32,
    ) {
        let x0 = (x * scale).floor().max(0.0) as i32 - 2;
        let y0 = (y * scale).floor().max(0.0) as i32 - 2;
        let x1 = ((x + w) * scale).ceil().min(self.w as f32) as i32 + 2;
        let y1 = ((y + h) * scale).ceil().min(self.h as f32) as i32 + 2;
        let cx = (x + w * 0.5) * scale;
        let cy = (y + h * 0.5) * scale;
        let hx = w * 0.5 * scale;
        let hy = h * 0.5 * scale;
        let r = radius * scale;
        let half = thickness * scale * 0.5;
        for py in y0.max(0)..y1.min(self.h as i32) {
            for px in x0.max(0)..x1.min(self.w as i32) {
                let dx = px as f32 + 0.5 - cx;
                let dy = py as f32 + 0.5 - cy;
                let d = rounded_box(dx, dy, hx, hy, r.min(hx).min(hy));
                let cov = (half - (d.abs() - half)).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend(px, py, c, cov);
                }
            }
        }
    }

    pub fn fill_circle(&mut self, cx: f32, cy: f32, radius: f32, c: Rgba, scale: f32) {
        let cx = cx * scale;
        let cy = cy * scale;
        let r = radius * scale;
        let x0 = (cx - r - 1.0).floor().max(0.0) as i32;
        let y0 = (cy - r - 1.0).floor().max(0.0) as i32;
        let x1 = (cx + r + 1.0).ceil().min(self.w as f32) as i32;
        let y1 = (cy + r + 1.0).ceil().min(self.h as f32) as i32;
        for py in y0..y1 {
            for px in x0..x1 {
                let dx = px as f32 + 0.5 - cx;
                let dy = py as f32 + 0.5 - cy;
                let d = (dx * dx + dy * dy).sqrt() - r;
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend(px, py, c, cov);
                }
            }
        }
    }

    /// Radial gradient fill inside a rounded rect region.
    pub fn radial_orb(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        inner: [f32; 3],
        outer: [f32; 3],
        alpha: f32,
        scale: f32,
    ) {
        let x0 = (x * scale).floor().max(0.0) as i32 - 1;
        let y0 = (y * scale).floor().max(0.0) as i32 - 1;
        let x1 = ((x + w) * scale).ceil().min(self.w as f32) as i32 + 1;
        let y1 = ((y + h) * scale).ceil().min(self.h as f32) as i32 + 1;
        let cx = (x + w * 0.5) * scale;
        let cy = (y + h * 0.5) * scale;
        let hx = w * 0.5 * scale;
        let hy = h * 0.5 * scale;
        let max_r = hx.max(hy).max(1.0);
        let center_x = cx - hx * 0.25;
        let center_y = cy - hy * 0.3;
        for py in y0.max(0)..y1.min(self.h as i32) {
            for px in x0.max(0)..x1.min(self.w as i32) {
                let dx = px as f32 + 0.5 - cx;
                let dy = py as f32 + 0.5 - cy;
                let d = rounded_box(dx, dy, hx, hy, hx.min(hy));
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov <= 0.0 {
                    continue;
                }
                let gx = px as f32 + 0.5 - center_x;
                let gy = py as f32 + 0.5 - center_y;
                let t = ((gx * gx + gy * gy).sqrt() / max_r).clamp(0.0, 1.0);
                let r = inner[0] + (outer[0] - inner[0]) * t;
                let g = inner[1] + (outer[1] - inner[1]) * t;
                let b = inner[2] + (outer[2] - inner[2]) * t;
                self.blend(px, py, Rgba::new(r, g, b, alpha), cov);
            }
        }
    }

    /// Capsule line segment between two logical points.
    pub fn stroke_line(
        &mut self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        width: f32,
        c: Rgba,
        scale: f32,
    ) {
        let ax = x0 * scale;
        let ay = y0 * scale;
        let bx = x1 * scale;
        let by = y1 * scale;
        let half = width * scale * 0.5;
        let min_x = (ax.min(bx) - half - 1.0).floor().max(0.0) as i32;
        let min_y = (ay.min(by) - half - 1.0).floor().max(0.0) as i32;
        let max_x = (ax.max(bx) + half + 1.0).ceil().min(self.w as f32) as i32;
        let max_y = (ay.max(by) + half + 1.0).ceil().min(self.h as f32) as i32;
        let dx = bx - ax;
        let dy = by - ay;
        let len2 = (dx * dx + dy * dy).max(1e-6);
        for py in min_y..max_y {
            for px in min_x..max_x {
                let qx = px as f32 + 0.5 - ax;
                let qy = py as f32 + 0.5 - ay;
                let t = ((qx * dx + qy * dy) / len2).clamp(0.0, 1.0);
                let ex = qx - t * dx;
                let ey = qy - t * dy;
                let d = (ex * ex + ey * ey).sqrt() - half;
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend(px, py, c, cov);
                }
            }
        }
    }

    /// Soft drop shadow under a rounded rectangle.
    pub fn shadow_rounded_rect(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        blur: f32,
        c: Rgba,
        scale: f32,
    ) {
        let pad = blur * 2.2;
        let x0 = ((x - pad) * scale).floor().max(0.0) as i32;
        let y0 = ((y - pad) * scale).floor().max(0.0) as i32;
        let x1 = ((x + w + pad) * scale).ceil().min(self.w as f32) as i32;
        let y1 = ((y + h + pad) * scale).ceil().min(self.h as f32) as i32;
        let cx = (x + w * 0.5) * scale;
        let cy = (y + h * 0.5) * scale;
        let hx = w * 0.5 * scale;
        let hy = h * 0.5 * scale;
        let r = radius * scale;
        let b = blur * scale;
        for py in y0..y1 {
            for px in x0..x1 {
                let dx = px as f32 + 0.5 - cx;
                let dy = py as f32 + 0.5 - cy;
                let d = rounded_box(dx, dy, hx, hy, r.min(hx).min(hy));
                let falloff = 0.5 - 0.5 * (d / b.max(0.001)).tanh();
                if falloff > 0.001 {
                    self.blend(px, py, c, falloff);
                }
            }
        }
    }
}

pub struct Fonts {
    state: RefCell<TextState>,
}

struct TextState {
    font_system: FontSystem,
    cache: SwashCache,
    shapes: HashMap<ShapeKey, Rc<TextShape>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FontWeight {
    Regular,
    Bold,
    Italic,
}

#[derive(Clone, Copy)]
pub struct Font<'a> {
    fonts: &'a Fonts,
    weight: FontWeight,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Ellipsis {
    None,
    Start,
    End,
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct ShapeKey {
    spans: Vec<(String, [u32; 4])>,
    size_bits: u32,
    line_height_bits: u32,
    width_bits: Option<u32>,
    weight: u8,
    wrap: bool,
    ellipsis: u8,
}

#[derive(Clone, Debug)]
pub struct TextGlyph {
    pub cache_key: cosmic_text::CacheKey,
    pub x: i32,
    pub y: i32,
    pub color: Rgba,
}

#[derive(Clone, Debug)]
pub struct TextLine {
    pub top: f32,
    pub baseline: f32,
    pub height: f32,
    pub width: f32,
    pub rtl: bool,
    pub glyphs: Vec<TextGlyph>,
}

#[derive(Clone, Debug, Default)]
pub struct TextShape {
    pub lines: Vec<TextLine>,
    pub width: f32,
    pub height: f32,
}

fn base_family() -> Family<'static> {
    #[cfg(target_os = "windows")]
    {
        Family::Name("Segoe UI")
    }
    #[cfg(not(target_os = "windows"))]
    {
        Family::SansSerif
    }
}

fn color_key(c: Rgba) -> [u32; 4] {
    [c.r.to_bits(), c.g.to_bits(), c.b.to_bits(), c.a.to_bits()]
}

impl Fonts {
    pub fn load() -> Self {
        Self {
            state: RefCell::new(TextState {
                font_system: FontSystem::new(),
                cache: SwashCache::new(),
                shapes: HashMap::new(),
            }),
        }
    }

    pub fn pick(&self, weight: FontWeight) -> Option<Font<'_>> {
        Some(Font { fonts: self, weight })
    }

    /// Shapes rich text once and caches the laid-out glyphs. Sizes and widths
    /// are physical pixels; callers scale logical metrics before calling.
    pub fn shape_spans(
        &self,
        weight: FontWeight,
        spans: &[(String, Rgba)],
        size_px: f32,
        line_height_px: f32,
        max_width_px: Option<f32>,
        wrap: bool,
        ellipsis: Ellipsis,
    ) -> Rc<TextShape> {
        let has_text = spans.iter().any(|(text, _)| !text.is_empty());
        if !has_text {
            return Rc::new(TextShape::default());
        }
        let key = ShapeKey {
            spans: spans
                .iter()
                .map(|(text, color)| (text.clone(), color_key(*color)))
                .collect(),
            size_bits: size_px.to_bits(),
            line_height_bits: line_height_px.to_bits(),
            width_bits: max_width_px.map(f32::to_bits),
            weight: match weight {
                FontWeight::Regular => 0,
                FontWeight::Bold => 1,
                FontWeight::Italic => 2,
            },
            wrap,
            ellipsis: match ellipsis {
                Ellipsis::None => 0,
                Ellipsis::Start => 1,
                Ellipsis::End => 2,
            },
        };
        {
            let state = self.state.borrow();
            if let Some(hit) = state.shapes.get(&key) {
                return hit.clone();
            }
        }

        let mut state = self.state.borrow_mut();
        if let Some(hit) = state.shapes.get(&key) {
            return hit.clone();
        }
        let state = &mut *state;
        let font_system = &mut state.font_system;
        let default_color = spans
            .first()
            .map(|(_, color)| *color)
            .unwrap_or(Rgba::rgb(1.0, 1.0, 1.0));
        let weight_value = match weight {
            FontWeight::Regular | FontWeight::Italic => Weight::NORMAL,
            FontWeight::Bold => Weight::BOLD,
        };
        let style = if weight == FontWeight::Italic {
            Style::Italic
        } else {
            Style::Normal
        };
        let make_attrs = |color: Rgba| -> Attrs<'static> {
            Attrs::new()
                .family(base_family())
                .weight(weight_value)
                .style(style)
                .color(CosmicColor::rgba(
                    (color.r.clamp(0.0, 1.0) * 255.0).round() as u8,
                    (color.g.clamp(0.0, 1.0) * 255.0).round() as u8,
                    (color.b.clamp(0.0, 1.0) * 255.0).round() as u8,
                    (color.a.clamp(0.0, 1.0) * 255.0).round() as u8,
                ))
        };
        let default_attrs = make_attrs(default_color);
        let rich: Vec<(&str, Attrs<'static>)> = spans
            .iter()
            .map(|(text, color)| (text.as_str(), make_attrs(*color)))
            .collect();

        let mut buffer = Buffer::new_empty(Metrics::new(size_px, line_height_px.max(1.0)));
        buffer.set_wrap(if wrap { Wrap::WordOrGlyph } else { Wrap::None });
        buffer.set_size(max_width_px, None);
        buffer.set_ellipsize(match ellipsis {
            Ellipsis::None => Ellipsize::None,
            Ellipsis::Start => Ellipsize::Start(EllipsizeHeightLimit::Lines(1)),
            Ellipsis::End => Ellipsize::End(EllipsizeHeightLimit::Lines(1)),
        });
        buffer.set_rich_text(rich, &default_attrs, Shaping::Advanced, None);
        buffer.shape_until_scroll(font_system, false);

        let mut lines = Vec::new();
        let mut width = 0.0_f32;
        let mut height = 0.0_f32;
        for run in buffer.layout_runs() {
            let mut glyphs = Vec::with_capacity(run.glyphs.len());
            let line_width = max_width_px.unwrap_or(run.line_w);
            let right_offset = if run.rtl {
                (line_width - run.line_w).max(0.0)
            } else {
                0.0
            };
            for glyph in run.glyphs {
                let physical = glyph.physical((-right_offset, run.line_y), 1.0);
                let color = glyph
                    .color_opt
                    .map(|c| {
                        let (r, g, b, a) = c.as_rgba_tuple();
                        Rgba::new(
                            r as f32 / 255.0,
                            g as f32 / 255.0,
                            b as f32 / 255.0,
                            a as f32 / 255.0,
                        )
                    })
                    .unwrap_or(default_color);
                glyphs.push(TextGlyph {
                    cache_key: physical.cache_key,
                    x: physical.x,
                    y: physical.y,
                    color,
                });
            }
            width = width.max(run.line_w);
            height = height.max(run.line_top + run.line_height);
            lines.push(TextLine {
                top: run.line_top,
                baseline: run.line_y,
                height: run.line_height,
                width: run.line_w,
                rtl: run.rtl,
                glyphs,
            });
        }
        let shape = Rc::new(TextShape { lines, width, height });
        if state.shapes.len() >= 128 {
            state.shapes.clear();
        }
        state.shapes.insert(key, shape.clone());
        shape
    }

    /// Blits a previously shaped text block at a physical-pixel origin.
    pub fn draw_shape(
        &self,
        canvas: &mut Canvas,
        shape: &TextShape,
        x: f32,
        y: f32,
        alpha: f32,
    ) {
        if alpha <= 0.001 || shape.lines.is_empty() {
            return;
        }
        let ox = x.round() as i32;
        let oy = y.round() as i32;
        let mut state = self.state.borrow_mut();
        let state = &mut *state;
        for line in &shape.lines {
            blit_line(state, canvas, line, ox, oy, alpha, None);
        }
    }

    /// Blits one laid-out line with an optional vertical alpha gradient.
    pub fn draw_line_faded(
        &self,
        canvas: &mut Canvas,
        line: &TextLine,
        x: f32,
        y: f32,
        alpha: f32,
        fade: Option<(f32, f32)>,
    ) {
        if alpha <= 0.001 || line.glyphs.is_empty() {
            return;
        }
        let ox = x.round() as i32;
        let oy = y.round() as i32;
        let mut state = self.state.borrow_mut();
        let state = &mut *state;
        blit_line(state, canvas, line, ox, oy, alpha, fade);
    }
}

fn blit_line(
    state: &mut TextState,
    canvas: &mut Canvas,
    line: &TextLine,
    ox: i32,
    oy: i32,
    alpha: f32,
    fade: Option<(f32, f32)>,
) {
    let font_system = &mut state.font_system;
    let cache = &mut state.cache;
    for glyph in &line.glyphs {
        let glyph_alpha = glyph.color.a * alpha;
        if glyph_alpha <= 0.001 {
            continue;
        }
        let base = CosmicColor::rgba(
            (glyph.color.r.clamp(0.0, 1.0) * 255.0).round() as u8,
            (glyph.color.g.clamp(0.0, 1.0) * 255.0).round() as u8,
            (glyph.color.b.clamp(0.0, 1.0) * 255.0).round() as u8,
            255,
        );
        cache.with_pixels(font_system, glyph.cache_key, base, |gx, gy, c| {
            let coverage = c.a() as f32 / 255.0;
            if coverage <= 0.0 {
                return;
            }
            let py = oy + glyph.y + gy;
            let fade_alpha = match fade {
                Some((top, bottom)) => sstep(top, bottom, py as f32),
                None => 1.0,
            };
            let a = coverage * glyph_alpha * fade_alpha;
            if a <= 0.0005 {
                return;
            }
            let pixel = Rgba::new(
                c.r() as f32 / 255.0,
                c.g() as f32 / 255.0,
                c.b() as f32 / 255.0,
                a,
            );
            canvas.blend(ox + glyph.x + gx, py, pixel, 1.0);
        });
    }
}

pub fn measure_text(font: Font<'_>, text: &str, size: f32) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    let spans = vec![(text.to_string(), Rgba::rgb(1.0, 1.0, 1.0))];
    font.fonts
        .shape_spans(
            font.weight,
            &spans,
            size,
            size * 1.2,
            None,
            false,
            Ellipsis::None,
        )
        .width
}

/// Draws one line of text with its top at y_top; returns the advance width.
/// Draws one line of text vertically centered on y_center using cap-height centering.
pub fn draw_text_centered(
    canvas: &mut Canvas,
    font: Font<'_>,
    text: &str,
    x: f32,
    y_center: f32,
    size: f32,
    color: Rgba,
    scale: f32,
) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    let spans = vec![(text.to_string(), color)];
    let shape = font.fonts.shape_spans(
        font.weight,
        &spans,
        size * scale,
        size * scale * 1.2,
        None,
        false,
        Ellipsis::None,
    );
    let baseline_offset = shape
        .lines
        .first()
        .map(|line| line.baseline)
        .unwrap_or(size * scale * 0.8);
    let target_baseline = (y_center + size * 0.35) * scale;
    font.fonts
        .draw_shape(canvas, &shape, x * scale, target_baseline - baseline_offset, 1.0);
    shape.width / scale
}

pub fn draw_text(
    canvas: &mut Canvas,
    font: Font<'_>,
    text: &str,
    x: f32,
    y_top: f32,
    size: f32,
    color: Rgba,
    scale: f32,
) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    let spans = vec![(text.to_string(), color)];
    let shape = font.fonts.shape_spans(
        font.weight,
        &spans,
        size * scale,
        size * scale * 1.2,
        None,
        false,
        Ellipsis::None,
    );
    font.fonts
        .draw_shape(canvas, &shape, x * scale, y_top * scale, 1.0);
    shape.width / scale
}
