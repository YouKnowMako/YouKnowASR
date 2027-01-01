//! Native renderers for the five kept overlays: Hex Dot Scope, Handy Pill,
//! Frosted Glass Pill, Titanium Orb, and Hex Classic.

use super::canvas::{
    draw_text, measure_text, rounded_box, sstep, wrap_text, Canvas, FontWeight, Fonts,
    Rgba,
};
use super::hex_scope::{self, palette, Frame, Processing, Scope, Stage, Tuning};
use fontdue::Font;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HudPhase {
    Idle,
    Loading,
    Recording,
    Processing,
    Done,
    Canceled,
    Error,
}

impl HudPhase {
    pub fn from_mode(mode: &str) -> Self {
        match mode {
            "loading" => Self::Loading,
            "recording" => Self::Recording,
            "processing" => Self::Processing,
            "done" => Self::Done,
            "canceled" => Self::Canceled,
            "error" => Self::Error,
            _ => Self::Idle,
        }
    }
    pub fn is_working(self) -> bool {
        matches!(self, Self::Loading | Self::Processing)
    }
    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Done | Self::Canceled | Self::Error)
    }
}

pub struct RenderInputs<'a> {
    pub fonts: &'a Fonts,
    pub scale: f32,
    pub phase: HudPhase,
    pub label: &'a str,
    pub show_text: bool,
    pub committed: &'a str,
    pub tentative: &'a str,
    pub hex_top: bool,
    pub preview: bool,
    pub level: f32,
    pub loudness: f32,
    pub time: f32,
    pub elapsed: f32,
    pub pop: f32,
    pub open: f32,
    pub leave: f32,
    pub bubble_alpha: f32,
    pub bars: &'a [f32; 9],
    pub spinner_angle: f32,
    pub caret_on: bool,
}

pub fn has_live_text(committed: &str, tentative: &str) -> bool {
    !committed.trim().is_empty() || !tentative.trim().is_empty()
}

fn accent() -> Rgba {
    Rgba::rgb(0xf2 as f32 / 255.0, 0x8c as f32 / 255.0, 0xbb as f32 / 255.0)
}

fn blend_alpha(c: Rgba, a: f32) -> Rgba {
    c.with_a(c.a * a)
}

fn status_color(phase: HudPhase) -> Rgba {
    match phase {
        HudPhase::Recording => Rgba::rgb(0.937, 0.267, 0.267),
        HudPhase::Processing | HudPhase::Loading => Rgba::rgb(0.22, 0.74, 0.97),
        HudPhase::Done => Rgba::rgb(0.063, 0.725, 0.506),
        HudPhase::Error => Rgba::rgb(0.984, 0.443, 0.522),
        HudPhase::Canceled => Rgba::rgb(0.63, 0.63, 0.67),
        HudPhase::Idle => Rgba::rgb(0.63, 0.63, 0.67),
    }
}

fn status_text<'a>(phase: HudPhase, label: &'a str) -> &'a str {
    match phase {
        HudPhase::Recording => "Listening",
        HudPhase::Processing => "Processing…",
        HudPhase::Loading => "Loading…",
        HudPhase::Idle => "Ready",
        _ => label,
    }
}

// ---------------------------------------------------------------------------
// Hex Dot Scope
// ---------------------------------------------------------------------------

pub fn scope_scratch_size(scale: f32) -> usize {
    let w = (136.0 * scale).round().max(1.0) as usize;
    let h = (56.0 * scale).round().max(1.0) as usize;
    w * h
}

pub struct ScopeScratch {
    pub pr: Vec<f32>,
    pub pg: Vec<f32>,
    pub pb: Vec<f32>,
    pub pa: Vec<f32>,
    pub shape: Vec<f32>,
}

impl ScopeScratch {
    pub fn new(size: usize) -> Self {
        Self {
            pr: vec![0.0; size],
            pg: vec![0.0; size],
            pb: vec![0.0; size],
            pa: vec![0.0; size],
            shape: vec![0.0; size],
        }
    }
    fn ensure(&mut self, size: usize) {
        if self.pr.len() < size {
            self.pr.resize(size, 0.0);
            self.pg.resize(size, 0.0);
            self.pb.resize(size, 0.0);
            self.pa.resize(size, 0.0);
            self.shape.resize(size, 0.0);
        }
        self.pr[..size].fill(0.0);
        self.pg[..size].fill(0.0);
        self.pb[..size].fill(0.0);
        self.pa[..size].fill(0.0);
    }
}

const BUBBLE_MAX_W: f32 = 560.0;
const BUBBLE_H: f32 = 32.0;
const BUBBLE_PAD_X: f32 = 14.0;
const BUBBLE_MARGIN_X: f32 = 8.0;
const BUBBLE_TEXT_SIZE: f32 = 13.0;
const BUBBLE_TOP_OFFSET: f32 = 23.0;

fn bubble_visible(inputs: &RenderInputs) -> bool {
    inputs.show_text
        && inputs.bubble_alpha > 0.001
        && (has_live_text(inputs.committed, inputs.tentative) || inputs.preview)
}

fn bubble_full_text(inputs: &RenderInputs) -> String {
    let stable = inputs.committed.trim();
    let tentative = inputs.tentative.trim();
    if tentative.is_empty() {
        stable.to_string()
    } else if stable.is_empty() {
        tentative.to_string()
    } else {
        format!("{stable} {tentative}")
    }
}

fn bubble_width(fonts: &Fonts, inputs: &RenderInputs) -> f32 {
    let font = fonts.pick(FontWeight::Regular);
    let plain = bubble_full_text(inputs);
    let text_w = font
        .map(|f| measure_text(f, &plain, BUBBLE_TEXT_SIZE))
        .unwrap_or(60.0);
    (text_w + BUBBLE_PAD_X * 2.0).clamp(44.0, BUBBLE_MAX_W)
}

/// Computes the Hex HUD window size (logical) including the live-text bubble.
pub fn hex_window_size(fonts: &Fonts, inputs: &RenderInputs) -> (f32, f32) {
    if !bubble_visible(inputs) {
        return (136.0, 56.0);
    }
    let bw = bubble_width(fonts, inputs);
    (
        136.0_f32.max(bw + BUBBLE_MARGIN_X * 2.0).ceil(),
        56.0 + BUBBLE_TOP_OFFSET,
    )
}

/// Computes the Hex Classic window size (logical) including the live-text bubble.
pub fn hex_classic_window_size(fonts: &Fonts, inputs: &RenderInputs) -> (f32, f32) {
    if !bubble_visible(inputs) {
        return CLASSIC_WINDOW;
    }
    let bw = bubble_width(fonts, inputs);
    (
        CLASSIC_WINDOW.0.max(bw + BUBBLE_MARGIN_X * 2.0).ceil(),
        CLASSIC_WINDOW.1 + BUBBLE_TOP_OFFSET,
    )
}

/// Keeps the newest end of the text, marking the hidden head with a leading ellipsis.
fn truncate_head_text(font: &Font, text: &str, size: f32, max_w: f32) -> String {
    if measure_text(font, text, size) <= max_w {
        return text.to_string();
    }
    let ell = "…";
    let ell_w = measure_text(font, ell, size);
    if max_w < ell_w {
        return String::new();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut start = chars.len();
    let mut width = ell_w;
    while start > 0 {
        let c = chars[start - 1];
        let cw = font.metrics(c, size).advance_width;
        if width + cw > max_w {
            break;
        }
        width += cw;
        start -= 1;
    }
    let mut out = String::from(ell);
    out.extend(chars[start..].iter());
    out
}

fn truncate_tail_text(font: &Font, text: &str, size: f32, max_w: f32) -> String {
    if measure_text(font, text, size) <= max_w {
        return text.to_string();
    }
    let ell = "…";
    let ell_w = measure_text(font, ell, size);
    if max_w <= ell_w {
        return String::new();
    }
    let mut out = String::new();
    let mut width = 0.0;
    for ch in text.chars() {
        let cw = font.metrics(ch, size).advance_width;
        if width + cw + ell_w > max_w {
            break;
        }
        out.push(ch);
        width += cw;
    }
    let trimmed = out.trim_end();
    format!("{trimmed}{ell}")
}

fn draw_hex_bubble(
    canvas: &mut Canvas,
    fonts: &Fonts,
    inputs: &RenderInputs,
    win_w: f32,
    alpha: f32,
) {
    let scale = inputs.scale;
    let font = fonts.pick(FontWeight::Regular);
    let bw = bubble_width(fonts, inputs)
        .min((win_w - BUBBLE_MARGIN_X * 2.0).max(44.0))
        .max(44.0);
    let bx = (win_w - bw) * 0.5;
    canvas.shadow_rounded_rect(
        bx,
        0.0,
        bw,
        BUBBLE_H,
        16.0,
        8.0,
        Rgba::new(0.0, 0.0, 0.0, 0.35 * alpha),
        scale,
    );
    canvas.fill_rounded_rect(
        bx,
        0.0,
        bw,
        BUBBLE_H,
        16.0,
        Rgba::new(
            0x15 as f32 / 255.0,
            0x15 as f32 / 255.0,
            0x17 as f32 / 255.0,
            0.95 * alpha,
        ),
        scale,
    );
    canvas.stroke_rounded_rect(
        bx + 0.5,
        0.5,
        bw - 1.0,
        BUBBLE_H - 1.0,
        15.5,
        1.0,
        Rgba::new(1.0, 1.0, 1.0, 0.10 * alpha),
        scale,
    );
    let Some(font) = font else { return };
    let inner_max = (bw - BUBBLE_PAD_X * 2.0).max(0.0);
    let stable = inputs.committed.trim();
    let tentative = inputs.tentative.trim();
    let tentative_shown = if tentative.is_empty() {
        String::new()
    } else {
        truncate_tail_text(font, tentative, BUBBLE_TEXT_SIZE, inner_max)
    };
    let tent_w = measure_text(font, &tentative_shown, BUBBLE_TEXT_SIZE);
    let sep = if !stable.is_empty() && !tentative_shown.is_empty() {
        " "
    } else {
        ""
    };
    let sep_w = if sep.is_empty() {
        0.0
    } else {
        font.metrics(' ', BUBBLE_TEXT_SIZE).advance_width
    };
    let stable_budget = (inner_max - tent_w - sep_w).max(0.0);
    let stable_shown = if stable.is_empty() {
        String::new()
    } else {
        truncate_head_text(font, stable, BUBBLE_TEXT_SIZE, stable_budget)
    };
    let stable_w = measure_text(font, &stable_shown, BUBBLE_TEXT_SIZE);
    let total = stable_w + if stable_shown.is_empty() || tentative_shown.is_empty() { 0.0 } else { sep_w } + tent_w;
    let mut pen = bx + ((bw - total) * 0.5).max(BUBBLE_PAD_X);
    let ty = (BUBBLE_H - BUBBLE_TEXT_SIZE * 1.2) * 0.5;
    if !stable_shown.is_empty() {
        pen += draw_text(
            canvas,
            font,
            &stable_shown,
            pen,
            ty,
            BUBBLE_TEXT_SIZE,
            Rgba::new(0.96, 0.96, 0.97, alpha),
            scale,
            0.0,
        );
    }
    if !sep.is_empty() && !stable_shown.is_empty() && !tentative_shown.is_empty() {
        pen += draw_text(
            canvas,
            font,
            sep,
            pen,
            ty,
            BUBBLE_TEXT_SIZE,
            Rgba::new(0.45, 0.45, 0.49, alpha),
            scale,
            0.0,
        );
    }
    if !tentative_shown.is_empty() {
        let _ = pen;
        draw_text(
            canvas,
            font,
            &tentative_shown,
            pen,
            ty,
            BUBBLE_TEXT_SIZE,
            Rgba::new(0.45, 0.45, 0.49, alpha),
            scale,
            0.0,
        );
    }
}

pub fn draw_hex_scope(
    canvas: &mut Canvas,
    fonts: &Fonts,
    inputs: &RenderInputs,
    scope: &Scope,
    scratch: &mut ScopeScratch,
    win_w: f32,
    win_h: f32,
) {
    let scale = inputs.scale;
    let has_bubble = win_h > 60.0;
    let canvas_top = if has_bubble { BUBBLE_TOP_OFFSET } else { 0.0 };
    let ox = ((win_w - 136.0) * 0.5 * scale).round() as i32;
    let oy = (canvas_top * scale).round() as i32;
    if has_bubble {
        let alpha = inputs.bubble_alpha.clamp(0.0, 1.0);
        draw_hex_bubble(canvas, fonts, inputs, win_w, alpha);
    }
    draw_scope(canvas, scope, scale, ox, oy, scratch);
}

fn draw_scope(
    canvas: &mut Canvas,
    scope: &Scope,
    dpr: f32,
    ox: i32,
    oy: i32,
    scratch: &mut ScopeScratch,
) {
    let pose = scope.pose();
    let pal = palette(true, &pose, scope.tuning().saturation);
    let w = (136.0 * dpr).round().max(1.0) as usize;
    let h = (56.0 * dpr).round().max(1.0) as usize;
    let n = w * h;
    scratch.ensure(n);
    let scale = pose.scale.max(0.001);
    let pixel = 1.0 / (dpr * scale);
    let softness = pose.softness.max(0.0);
    let aa = pixel * 0.75 + softness * 0.72;
    let half_w = pose.width * 0.5;
    let half_h = pose.height * 0.5;
    let radius = (pose.height * 0.5).clamp(0.0, pose.height * 0.5);
    let cols = scope.columns();
    let rows = scope.rows();
    let tuning = scope.tuning();
    let pitch = tuning.spacing;
    let center_offset_x = (cols as f32 - 1.0) * 0.5;
    let center_offset_y = (rows as f32 - 1.0) * 0.5;
    let shift = pose.shift;
    let unlit = 0.07;
    let full = 0.96;
    let curve = 0.9;
    let presence = 0.5 + 0.5 * pose.live.max(pose.cool);
    let cx = w as f32 * 0.5;
    let cy = h as f32 * 0.5;
    let dots = scope.dots();

    let composite = |pr: &mut [f32],
                     pg: &mut [f32],
                     pb: &mut [f32],
                     pa: &mut [f32],
                     idx: usize,
                     r: f32,
                     g: f32,
                     b: f32,
                     alpha_in: f32| {
        let alpha = alpha_in.clamp(0.0, 1.0);
        if alpha <= 0.0 {
            return;
        }
        let inv = 1.0 - alpha;
        pr[idx] = r * alpha + pr[idx] * inv;
        pg[idx] = g * alpha + pg[idx] * inv;
        pb[idx] = b * alpha + pb[idx] * inv;
        pa[idx] = alpha + pa[idx] * inv;
    };

    for y in 0..h {
        let wy = (y as f32 + 0.5 - cy) / dpr;
        for x in 0..w {
            let idx = y * w + x;
            let wx = (x as f32 + 0.5 - cx) / dpr;
            let px = wx / scale;
            let py = wy / scale;
            let dist = rounded_box(px, py, half_w, half_h, radius);
            let shape = sstep(aa, -aa, dist);
            scratch.shape[idx] = shape;
            // Shadow
            let shadow_dist = rounded_box(px, py - 3.0, half_w, half_h, radius);
            let shadow_alpha = pal.shadow[3] * (0.5 - 0.5 * (shadow_dist / 6.5).tanh());
            composite(
                &mut scratch.pr,
                &mut scratch.pg,
                &mut scratch.pb,
                &mut scratch.pa,
                idx,
                pal.shadow[0],
                pal.shadow[1],
                pal.shadow[2],
                shadow_alpha,
            );
            // Plate
            composite(
                &mut scratch.pr,
                &mut scratch.pg,
                &mut scratch.pb,
                &mut scratch.pa,
                idx,
                pal.plate[0],
                pal.plate[1],
                pal.plate[2],
                pal.plate[3] * shape,
            );
            // Rim
            let rim_cov = sstep(aa, -aa, dist.abs() - 0.3);
            composite(
                &mut scratch.pr,
                &mut scratch.pg,
                &mut scratch.pb,
                &mut scratch.pa,
                idx,
                pal.rim[0],
                pal.rim[1],
                pal.rim[2],
                pal.rim[3] * rim_cov,
            );
            // Glow
            if pose.glow > 0.01 {
                let reach = 34.0 + 20.0 * pose.glow;
                let len = (px * px + py * py).sqrt();
                let t = (len / reach).clamp(0.0, 1.0);
                let strength = 0.3 * 0.55 * pose.glow.min(1.0);
                let mr = pal.base[0] + (pal.core[0] - pal.base[0]) * 0.5;
                let mg = pal.base[1] + (pal.core[1] - pal.base[1]) * 0.5;
                let mb = pal.base[2] + (pal.core[2] - pal.base[2]) * 0.5;
                composite(
                    &mut scratch.pr,
                    &mut scratch.pg,
                    &mut scratch.pb,
                    &mut scratch.pa,
                    idx,
                    mr + (pal.base[0] - mr) * t,
                    mg + (pal.base[1] - mg) * t,
                    mb + (pal.base[2] - mb) * t,
                    strength * (1.0 - t) * shape,
                );
            }
        }
    }

    // Dots
    for j in 0..rows {
        for i in 0..cols {
            let ddx = (i as f32 - center_offset_x) * pitch + shift;
            let ddy = (j as f32 - center_offset_y) * pitch;
            let cap = -rounded_box(ddx, ddy, half_w, half_h, radius);
            let mask = sstep(1.4, 4.6, cap);
            if mask <= 0.0 {
                continue;
            }
            let dot = dots.get(j * cols + i).copied().unwrap_or([0.0, 0.0]);
            let power = dot[0].max(1e-5);
            let fresh = dot[1];
            let row_ratio = ddy.abs() / half_h.max(1e-4);
            let floor_alpha = unlit
                * (1.0 - 0.7 * sstep(0.35, 0.95, row_ratio))
                * presence
                * pose.grid;
            let alpha = floor_alpha
                + (full - floor_alpha) * power.powf(curve * (1.4 + (1.0 - 1.4) * fresh));
            let dot_radius = (0.25 + 0.17 * power.powf(0.6))
                * (1.0
                    + (0.82 + (1.0 - 0.82) * fresh - 1.0) * sstep(0.03, 0.2, power))
                * pitch;
            let core_mix = (power * power * 1.1).clamp(0.0, 0.9) * (0.3 + (1.0 - 0.3) * fresh);
            let cr = pal.base[0] + (pal.core[0] - pal.base[0]) * core_mix;
            let cg = pal.base[1] + (pal.core[1] - pal.base[1]) * core_mix;
            let cb = pal.base[2] + (pal.core[2] - pal.base[2]) * core_mix;
            let reach_px = (dot_radius * 2.0 + aa + 0.8) * dpr * scale;
            let dcx = cx + ddx * scale * dpr;
            let dcy = cy + ddy * scale * dpr;
            let x0 = (dcx - reach_px).floor().max(0.0) as i32;
            let x1 = ((dcx + reach_px).ceil() as i32).min(w as i32 - 1);
            let y0 = (dcy - reach_px).floor().max(0.0) as i32;
            let y1 = ((dcy + reach_px).ceil() as i32).min(h as i32 - 1);
            for y in y0..=y1 {
                let wy = (y as f32 + 0.5 - cy) / dpr;
                let py = wy / scale;
                for x in x0..=x1 {
                    let wx = (x as f32 + 0.5 - cx) / dpr;
                    let px = wx / scale;
                    let idx = y as usize * w + x as usize;
                    let shape = scratch.shape[idx];
                    if shape <= 0.0 {
                        continue;
                    }
                    let from_center = ((px - ddx) * (px - ddx) + (py - ddy) * (py - ddy)).sqrt();
                    if power > 0.05 {
                        let halo_alpha = 0.132
                            * power
                            * power
                            * mask
                            * shape
                            * sstep(aa, -aa, from_center - dot_radius * 2.0);
                        composite(
                            &mut scratch.pr,
                            &mut scratch.pg,
                            &mut scratch.pb,
                            &mut scratch.pa,
                            idx,
                            cr,
                            cg,
                            cb,
                            halo_alpha,
                        );
                    }
                    let core_alpha =
                        alpha * mask * shape * sstep(aa, -aa, from_center - dot_radius);
                    composite(
                        &mut scratch.pr,
                        &mut scratch.pg,
                        &mut scratch.pb,
                        &mut scratch.pa,
                        idx,
                        cr,
                        cg,
                        cb,
                        core_alpha,
                    );
                }
            }
        }
    }

    let opacity = pose.opacity;
    for i in 0..n {
        let a = scratch.pa[i] * opacity;
        if a <= 0.0005 {
            continue;
        }
        let x = i % w;
        let y = i / w;
        let inv = 1.0 / scratch.pa[i].max(1e-6);
        let r = (scratch.pr[i] * inv).clamp(0.0, 1.0);
        let g = (scratch.pg[i] * inv).clamp(0.0, 1.0);
        let b = (scratch.pb[i] * inv).clamp(0.0, 1.0);
        canvas.blend(x as i32 + ox, y as i32 + oy, Rgba::new(r, g, b, a), 1.0);
    }
}

// ---------------------------------------------------------------------------
// Handy Pill
// ---------------------------------------------------------------------------

pub const HANDY_WINDOW: (f32, f32) = (400.0, 120.0);
pub const HANDY_REST_W: f32 = 184.0;
pub const HANDY_WORK_W: f32 = 216.0;
pub const HANDY_OPEN_W: f32 = 392.0;
const HANDY_ROW_H: f32 = 40.0;
const HANDY_TEXT_SIZE: f32 = 15.0;
const HANDY_LINE_H: f32 = 20.25;
const HANDY_CAP_MAX: f32 = 64.0;

const HANDY_TEXT_PAD_X: f32 = 14.0;
const HANDY_TOP_PAD: f32 = 12.0;

/// Returns the cancel button's logical rect (x, y, w, h) in window coords.
pub fn draw_handy(
    canvas: &mut Canvas,
    inputs: &RenderInputs,
    cancel_rect: &mut Option<(f32, f32, f32, f32)>,
) -> (f32, f32) {
    let (win_w, win_h) = HANDY_WINDOW;
    let scale = inputs.scale;
    let phase = inputs.phase;
    let working = phase.is_working();
    let has_text = has_live_text(inputs.committed, inputs.tentative);
    let open_target = inputs.show_text && has_text;
    let open = if open_target {
        inputs.open.clamp(0.0, 1.0)
    } else {
        1.0 - inputs.open.clamp(0.0, 1.0)
    };
    let collapsed = working && !has_text;
    let compact_w = if collapsed { HANDY_WORK_W } else { HANDY_REST_W };
    let width = compact_w + (HANDY_OPEN_W - compact_w) * open;
    let pop = 0.92 + 0.08 * inputs.pop.clamp(0.0, 1.0);
    let width = width * pop;
    let alpha = (1.0 - inputs.leave.clamp(0.0, 1.0)) * inputs.pop.clamp(0.0, 1.0);

    let font = inputs.fonts.pick(FontWeight::Italic);
    let regular = inputs.fonts.pick(FontWeight::Regular);
    let shear = if inputs.fonts.italic.is_some() { 0.0 } else { 0.18 };
    let mut lines: Vec<String> = Vec::new();
    let mut text_block_h = 0.0;
    if open_target && inputs.show_text {
        if let Some(f) = font {
            let plain = if inputs.tentative.trim().is_empty() {
                inputs.committed.trim().to_string()
            } else if inputs.committed.trim().is_empty() {
                inputs.tentative.trim().to_string()
            } else {
                format!("{} {}", inputs.committed.trim(), inputs.tentative.trim())
            };
            let wrapped = wrap_text(f, &plain, HANDY_TEXT_SIZE, HANDY_OPEN_W - HANDY_TEXT_PAD_X * 2.0);
            let max_lines = ((HANDY_CAP_MAX - HANDY_TOP_PAD) / HANDY_LINE_H).floor() as usize + 1;
            let start = wrapped.len().saturating_sub(max_lines.max(1));
            lines = wrapped[start..].to_vec();
            let visible_h = (lines.len() as f32 * HANDY_LINE_H).min(HANDY_CAP_MAX - HANDY_TOP_PAD);
            text_block_h = HANDY_TOP_PAD + visible_h;
        }
    }
    let open_h = (text_block_h * open).clamp(0.0, HANDY_CAP_MAX);
    let card_h = HANDY_ROW_H + open_h;
    let card_w = width;
    let card_x = (win_w - card_w) * 0.5;
    let card_y = win_h - card_h;
    let row_y = card_y + card_h - HANDY_ROW_H;
    let radius = 24.0 + (16.0 - 24.0) * open + if collapsed { -6.0 * (1.0 - open) } else { 0.0 };
    let radius = radius.clamp(14.0, 24.0);

    let surface = Rgba::new(
        0x2c as f32 / 255.0,
        0x2b as f32 / 255.0,
        0x29 as f32 / 255.0,
        0.98 * alpha,
    );
    canvas.fill_rounded_rect(card_x, card_y, card_w, card_h, radius, surface, scale);
    canvas.stroke_rounded_rect(
        card_x + 0.5,
        card_y + 0.5,
        card_w - 1.0,
        card_h - 1.0,
        (radius - 0.5).max(0.0),
        1.0,
        Rgba::new(128.0 / 255.0, 128.0 / 255.0, 128.0 / 255.0, 0.2 * alpha),
        scale,
    );

    if open > 0.01 && !lines.is_empty() {
        if let Some(f) = font {
            let total_lines_h = lines.len() as f32 * HANDY_LINE_H;
            let full_text_h = HANDY_TOP_PAD + total_lines_h;
            let overflow = full_text_h > HANDY_CAP_MAX + 0.5;
            let start_y = if overflow {
                row_y - total_lines_h
            } else {
                card_y + HANDY_TOP_PAD + (open_h - full_text_h).max(0.0)
            };
            canvas.set_clip_logical(
                Some((card_x + 1.0, card_y + 1.0, card_w - 2.0, (row_y - card_y - 1.0).max(0.0))),
                scale,
            );
            for (i, line) in lines.iter().enumerate() {
                let ly = start_y + i as f32 * HANDY_LINE_H;
                let mut line_alpha = alpha * open;
                if overflow {
                    let from_top = (ly - card_y).max(0.0);
                    line_alpha *= sstep(0.0, 18.0, from_top);
                }
                draw_text(
                    canvas,
                    f,
                    line,
                    card_x + HANDY_TEXT_PAD_X,
                    ly + (HANDY_LINE_H - HANDY_TEXT_SIZE * 1.1) * 0.5,
                    HANDY_TEXT_SIZE,
                    Rgba::new(0.984, 0.984, 0.984, line_alpha),
                    scale,
                    shear,
                );
            }
            if !working && inputs.caret_on && open > 0.9 {
                if let Some(last) = lines.last() {
                    let w = measure_text(f, last, HANDY_TEXT_SIZE);
                    let caret_x = (card_x + HANDY_TEXT_PAD_X + w + 2.0)
                        .min(card_x + card_w - HANDY_TEXT_PAD_X - 2.0);
                    let caret_y = start_y
                        + (lines.len().saturating_sub(1)) as f32 * HANDY_LINE_H
                        + 3.0;
                    let caret_alpha = if overflow {
                        alpha * sstep(0.0, 18.0, (caret_y - card_y).max(0.0))
                    } else {
                        alpha
                    };
                    canvas.fill_rounded_rect(
                        caret_x,
                        caret_y,
                        2.0,
                        15.0,
                        1.0,
                        accent().with_a(caret_alpha * open),
                        scale,
                    );
                }
            }
            canvas.clear_clip();
        }
    }

    let row_mid = row_y + HANDY_ROW_H * 0.5;
    let accent = accent().with_a(alpha);
    let muted = Rgba::new(0.984, 0.984, 0.984, 0.6 * alpha);
    let hair = Rgba::new(128.0 / 255.0, 128.0 / 255.0, 128.0 / 255.0, 0.1 * alpha);

    let left_x = card_x + 15.0;
    if working {
        let r = 6.5;
        let cx = left_x + 3.5;
        let cy = row_mid;
        let mut seg = 0;
        while seg < 28 {
            let a0 = seg as f32 / 28.0 * std::f32::consts::TAU;
            let a1 = (seg as f32 + 0.8) / 28.0 * std::f32::consts::TAU;
            let (s, c) = a0.sin_cos();
            let (s2, c2) = a1.sin_cos();
            canvas.stroke_line(
                cx + c * r,
                cy + s * r,
                cx + c2 * r,
                cy + s2 * r,
                2.0,
                hair,
                scale,
            );
            seg += 1;
        }
        let mut k = 0;
        while k < 7 {
            let a0 = inputs.spinner_angle + k as f32 / 28.0 * std::f32::consts::TAU;
            let a1 = inputs.spinner_angle + (k as f32 + 0.8) / 28.0 * std::f32::consts::TAU;
            let (s, c) = a0.sin_cos();
            let (s2, c2) = a1.sin_cos();
            canvas.stroke_line(
                cx + c * r,
                cy + s * r,
                cx + c2 * r,
                cy + s2 * r,
                2.0,
                accent,
                scale,
            );
            k += 1;
        }
    } else if phase == HudPhase::Recording {
        let pulse = 0.5 + 0.5 * ((inputs.time * 1.9 * std::f32::consts::TAU / 1.9).sin());
        canvas.fill_circle(
            left_x + 3.5,
            row_mid,
            7.0 + 3.0 * pulse,
            Rgba::new(0xf2 as f32 / 255.0, 0x8c as f32 / 255.0, 0xbb as f32 / 255.0, 0.18 * alpha),
            scale,
        );
        canvas.fill_circle(left_x + 3.5, row_mid, 3.5, accent, scale);
    } else {
        canvas.fill_circle(left_x + 3.5, row_mid, 3.5, muted, scale);
    }

    if working {
        let label = match phase {
            HudPhase::Loading => "Loading model...",
            _ => "Transcribing...",
        };
        if let Some(f) = regular {
            let w = measure_text(f, label, 12.0);
            let tx = card_x + (card_w - w) * 0.5;
            draw_text(
                canvas,
                f,
                label,
                tx,
                row_mid - 12.0 * 0.6,
                12.0,
                muted,
                scale,
                0.0,
            );
        }
    } else {
        let bar_w = 4.0;
        let gap = 3.0;
        let total_w = 9.0 * bar_w + 8.0 * gap;
        let start_x = card_x + (card_w - total_w) * 0.5;
        let bar_color = if phase == HudPhase::Recording {
            accent
        } else {
            Rgba::new(0.63, 0.63, 0.67, alpha)
        };
        for (i, value) in inputs.bars.iter().enumerate() {
            let h = (3.0 + value.clamp(0.0, 1.0).powf(0.7) * 15.0).clamp(3.0, 18.0);
            let x = start_x + i as f32 * (bar_w + gap);
            canvas.fill_rounded_rect(x, row_mid - h * 0.5, bar_w, h, 2.0, bar_color, scale);
        }
    }

    let cancel_size = 22.0;
    let cancel_x = card_x + card_w - 10.0 - cancel_size;
    let cancel_y = row_mid - cancel_size * 0.5;
    if open > 0.5 && !working && phase == HudPhase::Recording {
        if let Some(f) = regular {
            let secs = inputs.elapsed.max(0.0) as u32;
            let timer = format!("{}:{:02}", secs / 60, secs % 60);
            let w = measure_text(f, &timer, 12.0);
            draw_text(
                canvas,
                f,
                &timer,
                cancel_x - 10.0 - w,
                row_mid - 12.0 * 0.6,
                12.0,
                Rgba::new(0.5, 0.5, 0.5, alpha * open),
                scale,
                0.0,
            );
        }
    }
    canvas.fill_circle(
        cancel_x + cancel_size * 0.5,
        cancel_y + cancel_size * 0.5,
        cancel_size * 0.5,
        hair,
        scale,
    );
    let xc = cancel_x + cancel_size * 0.5;
    let yc = cancel_y + cancel_size * 0.5;
    let xr = 4.5;
    canvas.stroke_line(xc - xr, yc - xr, xc + xr, yc + xr, 1.6, muted, scale);
    canvas.stroke_line(xc + xr, yc - xr, xc - xr, yc + xr, 1.6, muted, scale);
    *cancel_rect = Some((cancel_x, cancel_y, cancel_size, cancel_size));

    (win_w, win_h)
}

// ---------------------------------------------------------------------------
// Frosted Glass Pill
// ---------------------------------------------------------------------------

pub const FROSTED_WINDOW: (f32, f32) = (272.0, 96.0);

pub fn draw_frosted(canvas: &mut Canvas, inputs: &RenderInputs) -> (f32, f32) {
    let (win_w, win_h) = FROSTED_WINDOW;
    let scale = inputs.scale;
    let font = inputs.fonts.pick(FontWeight::Regular);
    let mono = inputs.fonts.pick(FontWeight::Regular);
    let status = status_text(inputs.phase, inputs.label);
    let text_w = mono.map(|f| measure_text(f, status, 12.0)).unwrap_or(60.0);
    let card_h = 44.0;
    let card_w = (16.0 + 10.0 + 12.0 + 30.5 + 12.0 + text_w + 16.0).max(120.0);
    let x = (win_w - card_w) * 0.5;
    let y = (win_h - card_h) * 0.5;
    let r = card_h * 0.5;
    // Shadow
    canvas.shadow_rounded_rect(
        x,
        y + 2.0,
        card_w,
        card_h,
        r,
        7.0,
        Rgba::new(0.0, 0.0, 0.0, 0.22),
        scale,
    );
    // Frosted glass body
    canvas.fill_rounded_rect(
        x,
        y,
        card_w,
        card_h,
        r,
        Rgba::new(20.0 / 255.0, 23.0 / 255.0, 32.0 / 255.0, 0.82),
        scale,
    );
    // Subtle top highlight to suggest blur
    canvas.fill_rounded_rect(
        x + 2.0,
        y + 2.0,
        card_w - 4.0,
        card_h * 0.45,
        r - 2.0,
        Rgba::new(1.0, 1.0, 1.0, 0.055),
        scale,
    );
    // Outer ring + border
    canvas.stroke_rounded_rect(
        x - 1.0,
        y - 1.0,
        card_w + 2.0,
        card_h + 2.0,
        r + 1.0,
        1.0,
        Rgba::new(0.0, 0.0, 0.0, 0.25),
        scale,
    );
    canvas.stroke_rounded_rect(
        x + 0.5,
        y + 0.5,
        card_w - 1.0,
        card_h - 1.0,
        r - 0.5,
        1.0,
        Rgba::new(1.0, 1.0, 1.0, 0.22),
        scale,
    );
    let cy = y + card_h * 0.5;
    // Status dot
    let dot_x = x + 16.0 + 5.0;
    let dot_color = status_color(inputs.phase);
    if inputs.phase == HudPhase::Recording {
        let pulse = 0.5 + 0.5 * (inputs.time * 4.2).sin();
        canvas.fill_circle(dot_x, cy, 5.0 + 2.0 * pulse, dot_color.with_a(0.25 * pulse), scale);
    }
    canvas.fill_circle(dot_x, cy, 5.0, dot_color, scale);
    // Wave bars
    let bases = [7.0_f32, 15.0, 22.0, 13.0, 19.0, 10.0];
    let active_boost = match inputs.phase {
        HudPhase::Recording => (0.35 + inputs.level * 1.15).clamp(0.35, 1.0),
        HudPhase::Processing => 0.48,
        _ => 0.28,
    };
    let bar_x = dot_x + 5.0 + 12.0;
    for (i, base) in bases.iter().enumerate() {
        let wave = if inputs.phase == HudPhase::Recording {
            0.72 + 0.28 * ((i as f32 * 1.4 + inputs.level * 12.0).sin())
        } else {
            0.65
        };
        let h = (base * active_boost * wave).max(4.0);
        let bx = bar_x + i as f32 * 5.5;
        canvas.fill_rounded_rect(
            bx,
            cy - h * 0.5,
            3.0,
            h,
            1.5,
            Rgba::new(0.973, 0.98, 0.988, 1.0),
            scale,
        );
    }
    // Label
    if let Some(f) = mono {
        draw_text(
            canvas,
            f,
            status,
            bar_x + 30.5 + 12.0,
            cy - 12.0 * 0.62,
            12.0,
            Rgba::new(0.945, 0.961, 0.976, 1.0),
            scale,
            0.0,
        );
    }
    let _ = font;
    (win_w, win_h)
}

// ---------------------------------------------------------------------------
// Titanium Orb
// ---------------------------------------------------------------------------

pub const ORB_WINDOW: (f32, f32) = (140.0, 140.0);

pub fn draw_orb(canvas: &mut Canvas, inputs: &RenderInputs) -> (f32, f32) {
    let (win_w, win_h) = ORB_WINDOW;
    let scale = inputs.scale;
    let cx = win_w * 0.5;
    let cy = win_h * 0.5;
    let ring_color = match inputs.phase {
        HudPhase::Recording => Rgba::new(0.937, 0.267, 0.267, 0.55),
        HudPhase::Processing | HudPhase::Loading => Rgba::new(0.22, 0.74, 0.97, 0.6),
        HudPhase::Done => Rgba::new(0.063, 0.725, 0.506, 0.6),
        _ => Rgba::new(0.63, 0.63, 0.67, 0.4),
    };
    let ring_alpha = if inputs.phase == HudPhase::Recording {
        let pulse = 0.5 + 0.5 * (inputs.time * 4.0).sin();
        0.55 + 0.45 * pulse
    } else {
        1.0
    };
    // Outer ring
    let ring_r = 43.0;
    let mut seg = 0;
    while seg < 72 {
        let a0 = seg as f32 / 72.0 * std::f32::consts::TAU;
        let a1 = (seg as f32 + 1.0) / 72.0 * std::f32::consts::TAU;
        let (s, c) = a0.sin_cos();
        let (s2, c2) = a1.sin_cos();
        canvas.stroke_line(
            cx + c * ring_r,
            cy + s * ring_r,
            cx + c2 * ring_r,
            cy + s2 * ring_r,
            2.0,
            ring_color.with_a(ring_color.a * ring_alpha),
            scale,
        );
        seg += 1;
    }
    // Shadow
    canvas.fill_circle(
        cx,
        cy + 2.0,
        31.0,
        Rgba::new(0.0, 0.0, 0.0, 0.35),
        scale,
    );
    // Orb body
    canvas.radial_orb(
        cx - 31.0,
        cy - 31.0,
        62.0,
        62.0,
        [0x27 as f32 / 255.0, 0x28 as f32 / 255.0, 0x2e as f32 / 255.0],
        [0x0b as f32 / 255.0, 0x0c as f32 / 255.0, 0x0e as f32 / 255.0],
        1.0,
        scale,
    );
    canvas.stroke_rounded_rect(
        cx - 30.5,
        cy - 30.5,
        61.0,
        61.0,
        30.5,
        1.0,
        Rgba::new(1.0, 1.0, 1.0, 0.2),
        scale,
    );
    // Wave bars
    let bases = [8.0_f32, 17.0, 26.0, 17.0, 8.0];
    let active_boost = match inputs.phase {
        HudPhase::Recording => (0.35 + inputs.level * 1.15).clamp(0.35, 1.0),
        HudPhase::Processing => 0.48,
        _ => 0.28,
    };
    for (i, base) in bases.iter().enumerate() {
        let wave = if inputs.phase == HudPhase::Recording {
            0.72 + 0.28 * ((i as f32 * 1.4 + inputs.level * 12.0).sin())
        } else {
            0.65
        };
        let h = (base * active_boost * wave).max(4.0);
        let bx = cx - 14.0 + i as f32 * 6.5;
        canvas.fill_rounded_rect(
            bx,
            cy - h * 0.5,
            3.5,
            h,
            1.75,
            Rgba::new(0.98, 0.98, 0.99, 0.95),
            scale,
        );
    }
    // Status dot
    let dot_x = cx + 24.0;
    let dot_y = cy - 24.0;
    canvas.fill_circle(
        dot_x,
        dot_y,
        7.0,
        Rgba::new(0x0b as f32 / 255.0, 0x0c as f32 / 255.0, 0x0e as f32 / 255.0, 1.0),
        scale,
    );
    canvas.fill_circle(dot_x, dot_y, 5.0, status_color(inputs.phase), scale);
    (win_w, win_h)
}

// ---------------------------------------------------------------------------
// Hex Classic
// ---------------------------------------------------------------------------

pub const CLASSIC_WINDOW: (f32, f32) = (136.0, 56.0);

pub fn draw_hex_classic(
    canvas: &mut Canvas,
    fonts: &Fonts,
    inputs: &RenderInputs,
    win_w: f32,
    win_h: f32,
) -> (f32, f32) {
    let scale = inputs.scale;
    let has_bubble = win_h > 60.0;
    let area_top = if has_bubble { BUBBLE_TOP_OFFSET } else { 0.0 };
    let area_h = CLASSIC_WINDOW.1;
    if has_bubble {
        let alpha = inputs.bubble_alpha.clamp(0.0, 1.0);
        draw_hex_bubble(canvas, fonts, inputs, win_w, alpha);
    }
    let active = inputs.phase == HudPhase::Recording;
    let processing = inputs.phase.is_working();
    let failed = matches!(inputs.phase, HudPhase::Error | HudPhase::Canceled);
    let stroke = if failed {
        Rgba::rgb(1.0, 97.0 / 255.0, 79.0 / 255.0)
    } else if processing {
        Rgba::rgb(179.0 / 255.0, 199.0 / 255.0, 230.0 / 255.0)
    } else {
        Rgba::rgb(242.0 / 255.0, 239.0 / 255.0, 232.0 / 255.0)
    };
    let opacity = if matches!(inputs.phase, HudPhase::Idle | HudPhase::Done) {
        0.55
    } else {
        0.96
    };
    let cap_w = 120.0;
    let cap_h = 36.0;
    let x = (win_w - cap_w) * 0.5;
    let y = area_top + (area_h - cap_h) * 0.5;
    canvas.shadow_rounded_rect(
        x,
        y + 2.0,
        cap_w,
        cap_h,
        cap_h * 0.5,
        10.0,
        Rgba::new(0.0, 0.0, 0.0, 0.5),
        scale,
    );
    canvas.fill_rounded_rect(
        x,
        y,
        cap_w,
        cap_h,
        cap_h * 0.5,
        Rgba::new(17.0 / 255.0, 17.0 / 255.0, 20.0 / 255.0, 0.94),
        scale,
    );
    canvas.stroke_rounded_rect(
        x + 0.5,
        y + 0.5,
        cap_w - 1.0,
        cap_h - 1.0,
        cap_h * 0.5 - 0.5,
        1.0,
        Rgba::new(1.0, 1.0, 1.0, 0.12),
        scale,
    );
    let wave_w = 92.0;
    let wave_h = 20.0;
    let wave_x = (win_w - wave_w) * 0.5;
    let wave_y = area_top + (area_h - wave_h) * 0.5;
    let mut prev: Option<(f32, f32)> = None;
    let points = 41;
    for i in 0..points {
        let t = i as f32 / (points - 1) as f32;
        let px = wave_x + t * wave_w;
        let env = (std::f32::consts::PI * t).sin();
        let wave = if active {
            (i as f32 * 0.62 + inputs.level * 10.0).sin() * inputs.level.max(0.25) * 6.4
        } else if processing {
            (i as f32 * 0.42 + 1.4).sin() * 2.0
        } else {
            0.0
        };
        let py = wave_y + wave_h * 0.5 - wave * env;
        if let Some((qx, qy)) = prev {
            canvas.stroke_line(qx, qy, px, py, 1.6, stroke.with_a(opacity), scale);
        }
        prev = Some((px, py));
    }
    (win_w, win_h)
}

// ---------------------------------------------------------------------------
// Hex stage helper
// ---------------------------------------------------------------------------

pub fn stage_for_phase(phase: HudPhase) -> Stage {
    match phase {
        HudPhase::Recording => Stage::Recording,
        HudPhase::Processing | HudPhase::Loading => Stage::Processing,
        HudPhase::Done => Stage::Done,
        HudPhase::Canceled | HudPhase::Error => Stage::Failed,
        HudPhase::Idle => Stage::Recording,
    }
}

pub fn new_scope() -> Scope {
    let tuning = Tuning {
        processing: Processing::Flow,
        ..Tuning::default()
    };
    let _ = hex_scope::PLATE_HEIGHT;
    Scope::new(tuning)
}

pub fn advance_scope(
    scope: &mut Scope,
    dt: f32,
    phase: HudPhase,
    preview: bool,
    loudness: f32,
    time: f32,
    visible: bool,
) {
    let stage = stage_for_phase(phase);
    let loudness = if preview {
        hex_scope::demo_loudness(time)
    } else if stage == Stage::Recording {
        loudness
    } else {
        -120.0
    };
    let frame = Frame {
        stage,
        visible,
        loudness,
        reduce_motion: false,
    };
    scope.advance(dt, frame);
}
