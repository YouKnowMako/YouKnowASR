//! Small software rasterizer for the native HUD: premultiplied BGRA pixels,
//! SDF rounded rectangles and circles, and fontdue glyph blitting.

use fontdue::Font;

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
    pub regular: Option<Font>,
    pub bold: Option<Font>,
    pub italic: Option<Font>,
}

fn font_dir() -> String {
    std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into()) + "\\Fonts\\"
}

fn load_font(name: &str) -> Option<Font> {
    let bytes = std::fs::read(format!("{}{}", font_dir(), name)).ok()?;
    Font::from_bytes(bytes, fontdue::FontSettings::default()).ok()
}

impl Fonts {
    pub fn load() -> Self {
        let regular = load_font("segoeui.ttf").or_else(|| load_font("arial.ttf"));
        let bold = load_font("segoeuib.ttf");
        let italic = load_font("segoeuii.ttf");
        Self {
            regular,
            bold,
            italic,
        }
    }

    pub fn pick(&self, weight: FontWeight) -> Option<&Font> {
        match weight {
            FontWeight::Regular => self.regular.as_ref(),
            FontWeight::Bold => self.bold.as_ref().or(self.regular.as_ref()),
            FontWeight::Italic => self.italic.as_ref().or(self.regular.as_ref()),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FontWeight {
    Regular,
    Bold,
    Italic,
}

pub fn measure_text(font: &Font, text: &str, size: f32) -> f32 {
    let mut width = 0.0;
    for ch in text.chars() {
        let metrics = font.metrics(ch, size);
        width += metrics.advance_width;
    }
    width
}

/// Draws one line of text with its top at `y_top`; returns the advance width.
pub fn draw_text(
    canvas: &mut Canvas,
    font: &Font,
    text: &str,
    x: f32,
    y_top: f32,
    size: f32,
    color: Rgba,
    scale: f32,
    shear: f32,
) -> f32 {
    let baseline = (y_top + size * 0.80) * scale;
    let mut pen = x * scale;
    for ch in text.chars() {
        let (metrics, bitmap) = font.rasterize(ch, size * scale);
        if metrics.width > 0 && metrics.height > 0 {
            let gx = pen + metrics.xmin as f32;
            let gy = baseline - (metrics.ymin + metrics.height as i32) as f32;
            for row in 0..metrics.height {
                let py = gy.round() as i32 + row as i32;
                let shift = if shear != 0.0 {
                    ((baseline - (gy + row as f32)) * shear).round() as i32
                } else {
                    0
                };
                for col in 0..metrics.width {
                    let cov = bitmap[row * metrics.width + col] as f32 / 255.0;
                    if cov > 0.0 {
                        let px = gx.round() as i32 + col as i32 + shift;
                        canvas.blend(px, py, color, cov);
                    }
                }
            }
        }
        pen += metrics.advance_width;
    }
    pen / scale - x
}

/// Truncates `text` with an ellipsis so it fits `max_width`.
pub fn fit_text(font: &Font, text: &str, size: f32, max_width: f32) -> String {
    if measure_text(font, text, size) <= max_width {
        return text.to_string();
    }
    let ellipsis = "…";
    let ell_w = measure_text(font, ellipsis, size);
    let mut out = String::new();
    let mut width = 0.0;
    for ch in text.chars() {
        let w = font.metrics(ch, size).advance_width;
        if width + w + ell_w > max_width {
            break;
        }
        out.push(ch);
        width += w;
    }
    out.push('…');
    out
}

/// Splits `text` into lines that fit `max_width`, newest lines last.
pub fn wrap_text(font: &Font, text: &str, size: f32, max_width: f32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for paragraph in text.split('\n') {
        let mut current = String::new();
        let mut current_w = 0.0;
        for word in paragraph.split_whitespace() {
            let word_w = measure_text(font, word, size);
            let space_w = if current.is_empty() {
                0.0
            } else {
                font.metrics(' ', size).advance_width
            };
            if !current.is_empty() && current_w + space_w + word_w > max_width {
                lines.push(std::mem::take(&mut current));
                current_w = 0.0;
            }
            if !current.is_empty() {
                current.push(' ');
                current_w += space_w;
            }
            if word_w > max_width {
                let fitted = fit_text(font, word, size, max_width);
                current.push_str(&fitted);
                current_w += measure_text(font, &fitted, size);
            } else {
                current.push_str(word);
                current_w += word_w;
            }
        }
        if !current.is_empty() || paragraph.is_empty() {
            lines.push(current);
        }
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}
