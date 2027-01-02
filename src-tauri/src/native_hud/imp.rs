//! Windows native HUD runtime: owns the layered window and renders every
//! overlay in Rust at 60 fps only while visible, idling at near-zero CPU.

use super::canvas::{Canvas, Fonts};
use super::draw::{self, HandyAnim, HudPhase, RenderInputs, ScopeScratch};
use super::hex_scope::{self, Scope, Stage};
use super::win::{self, LayeredWindow};
use crate::settings::OverlayStyle;
use crate::state::AppState;
use crate::OverlayConfigPayload;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

enum HudCommand {
    Config(OverlayConfigPayload),
    Show { mode: String, label: String },
    Hide,
    Partial { committed: String, tentative: String },
    Level(f32),
    Loudness(f32),
    Preview(bool),
}

static HUD_TX: OnceLock<Mutex<Option<Sender<HudCommand>>>> = OnceLock::new();

fn send(cmd: HudCommand) {
    if let Some(tx) = HUD_TX.get().and_then(|slot| slot.lock().ok()).and_then(|g| g.clone()) {
        let _ = tx.send(cmd);
    }
}

pub fn init(app: AppHandle) {
    let (tx, rx) = mpsc::channel::<HudCommand>();
    if HUD_TX.set(Mutex::new(Some(tx))).is_err() {
        return;
    }
    let _ = thread::Builder::new()
        .name("youknowasr-native-hud".into())
        .spawn(move || run_hud(app, rx));
}

pub fn set_config(cfg: OverlayConfigPayload) {
    send(HudCommand::Config(cfg));
}

pub fn show(mode: &str, label: &str) {
    send(HudCommand::Show {
        mode: mode.to_string(),
        label: label.to_string(),
    });
}

pub fn hide() {
    send(HudCommand::Hide);
}

pub fn set_partial(committed: &str, tentative: &str) {
    send(HudCommand::Partial {
        committed: committed.to_string(),
        tentative: tentative.to_string(),
    });
}

pub fn set_level(level: f32) {
    send(HudCommand::Level(level));
}

pub fn set_loudness(db: f32) {
    send(HudCommand::Loudness(db));
}

pub fn set_preview(preview: bool) {
    send(HudCommand::Preview(preview));
}

fn ease_out_quint(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(5)
}

struct HudRuntime {
    style: OverlayStyle,
    show_text: bool,
    hex_top: bool,
    hex_gap: f64,
    phase: HudPhase,
    label: String,
    committed: String,
    tentative: String,
    level: f32,
    loudness: f32,
    preview: bool,
    visible: bool,
    shown_at: Instant,
    phase_at: Instant,
    recording_at: Option<Instant>,
    leave_at: Option<Instant>,
    hiding_at: Option<Instant>,
    bubble_alpha: f32,
    open_t: f32,
    bars: [f32; 9],
    spinner_angle: f32,
    last_render: Instant,
    scope: Scope,
    last_stage: Option<Stage>,
    cancel_rect: Option<(f32, f32, f32, f32)>,
    interactive_rect: Option<(f32, f32, f32, f32)>,
    handy_anim: HandyAnim,
    finalizing: bool,
    frame_dt: f32,
    window_pos: (i32, i32),
    window_size: (i32, i32),
    scale: f32,
}

impl HudRuntime {
    fn new() -> Self {
        let now = Instant::now();
        Self {
            style: OverlayStyle::HexHud,
            show_text: true,
            hex_top: false,
            hex_gap: 24.0,
            phase: HudPhase::Idle,
            label: String::new(),
            committed: String::new(),
            tentative: String::new(),
            level: 0.0,
            loudness: -120.0,
            preview: false,
            visible: false,
            shown_at: now,
            phase_at: now,
            recording_at: None,
            leave_at: None,
            hiding_at: None,
            bubble_alpha: 0.0,
            open_t: 0.0,
            bars: [0.15; 9],
            spinner_angle: 0.0,
            last_render: now,
            scope: draw::new_scope(),
            last_stage: None,
            cancel_rect: None,
            interactive_rect: None,
            handy_anim: HandyAnim::default(),
            finalizing: false,
            frame_dt: 0.016,
            window_pos: (0, 0),
            window_size: (0, 0),
            scale: 1.0,
        }
    }

    fn handle(&mut self, cmd: HudCommand, window: &mut LayeredWindow) {
        let now = Instant::now();
        match cmd {
            HudCommand::Config(cfg) => {
                let style_changed = cfg.style != self.style;
                self.style = cfg.style;
                self.show_text = cfg.show_overlay_text;
                if !self.show_text {
                    self.open_t = 0.0;
                    self.bubble_alpha = 0.0;
                    self.handy_anim.reset();
                }
                let (top, gap) = crate::hex_anchor_prefs();
                self.hex_top = top;
                self.hex_gap = gap;
                if cfg.style == OverlayStyle::None {
                    window.hide();
                    self.visible = false;
                    self.hiding_at = None;
                } else if style_changed && self.visible {
                    self.shown_at = now;
                    self.bubble_alpha = 0.0;
                }
            }
            HudCommand::Show { mode, label } => {
                self.hiding_at = None;
                let requested = HudPhase::from_mode(&mode);
                let was_visible = self.visible;
                let prev = self.phase;
                let has_live = draw::has_live_text(&self.committed, &self.tentative);
                let mut phase = requested;
                self.finalizing = false;
                if requested == HudPhase::Processing
                    && was_visible
                    && prev == HudPhase::Recording
                    && has_live
                {
                    phase = HudPhase::Recording;
                    self.finalizing = true;
                    self.phase_at = now;
                    self.level = 0.0;
                    self.loudness = -120.0;
                } else if requested == HudPhase::Done
                    && has_live
                    && self.style == OverlayStyle::HexHud
                {
                    phase = HudPhase::Recording;
                    self.level = 0.0;
                    self.loudness = -120.0;
                    self.hiding_at = Some(now);
                }
                self.phase = phase;
                self.label = label;
                if !was_visible || prev != phase {
                    self.phase_at = now;
                }
                if !was_visible {
                    self.shown_at = now;
                    self.open_t = 0.0;
                    self.leave_at = None;
                    self.cancel_rect = None;
                    self.interactive_rect = None;
                    self.handy_anim.reset();
                }
                if phase == HudPhase::Recording && prev != HudPhase::Recording {
                    self.scope.restart(false);
                    self.last_stage = None;
                    self.recording_at = Some(now);
                } else if phase != HudPhase::Recording {
                    self.recording_at = None;
                }
                if phase == HudPhase::Loading
                    || (phase == HudPhase::Recording && prev != HudPhase::Recording)
                {
                    self.committed.clear();
                    self.tentative.clear();
                }
                if phase == HudPhase::Idle || phase == HudPhase::Canceled {
                    self.level = 0.0;
                    self.loudness = -120.0;
                }
                if phase.is_terminal() && self.style == OverlayStyle::HandyPill {
                    self.leave_at = Some(now);
                }
                self.visible = true;
            }
            HudCommand::Hide => {
                if self.visible {
                    self.hiding_at = Some(now);
                    self.preview = false;
                    self.cancel_rect = None;
                } else {
                    window.hide();
                    window.set_hit_test_rect(None);
                    self.visible = false;
                    self.preview = false;
                    self.leave_at = None;
                    self.cancel_rect = None;
                    self.interactive_rect = None;
                    self.handy_anim.reset();
                    self.bubble_alpha = 0.0;
                    self.open_t = 0.0;
                    self.scope.restart(false);
                }
            }
            HudCommand::Partial {
                committed,
                tentative,
            } => {
                self.committed = committed;
                self.tentative = tentative;
            }
            HudCommand::Level(level) => self.level = level.clamp(0.0, 1.0),
            HudCommand::Loudness(db) => self.loudness = db,
            HudCommand::Preview(preview) => self.preview = preview,
        }
    }

    fn tick(&mut self, dt: f32, now: Instant) {
        self.frame_dt = dt;
        if self.finalizing && now.duration_since(self.phase_at).as_secs_f32() >= 0.35 {
            self.finalizing = false;
            self.phase = HudPhase::Processing;
            self.phase_at = now;
            self.recording_at = None;
        }
        let has_text = draw::has_live_text(&self.committed, &self.tentative);
        let open_target = self.show_text && has_text;
        if open_target {
            self.open_t = (self.open_t + dt / 0.46).min(1.0);
        } else {
            self.open_t = (self.open_t - dt / 0.46).max(0.0);
        }
        let bubble_target = if self.show_text && (has_text || self.preview) {
            1.0
        } else {
            0.0
        };
        self.bubble_alpha += (bubble_target - self.bubble_alpha) * (1.0 - (-dt / 0.09).exp());
        self.spinner_angle = (self.spinner_angle + dt * std::f32::consts::TAU / 0.7)
            % std::f32::consts::TAU;
        let recording = self.phase == HudPhase::Recording;
        let envelopes = [0.45_f32, 0.7, 0.95, 0.75, 1.0, 0.8, 0.95, 0.65, 0.45];
        let time = now.duration_since(self.shown_at).as_secs_f32();
        for (i, bar) in self.bars.iter_mut().enumerate() {
            let target = if recording {
                let wobble = 0.75 + 0.25 * (time * 9.0 + i as f32 * 1.1).sin();
                (self.level * envelopes[i] * wobble).clamp(0.0, 1.0)
            } else {
                0.12
            };
            *bar += (target - *bar) * (1.0 - (-dt * 16.0).exp());
        }
    }

    fn render(
        &mut self,
        window: &mut LayeredWindow,
        canvas: &mut Canvas,
        scratch: &mut ScopeScratch,
        fonts: &Fonts,
        now: Instant,
    ) {
        if self.style == OverlayStyle::None {
            window.hide();
            self.visible = false;
            return;
        }
        let mon = win::primary_monitor();
        self.scale = mon.scale;
        let scale = self.scale;
        let time = now.duration_since(self.shown_at).as_secs_f32();
        let elapsed = self
            .recording_at
            .map(|t| now.duration_since(t).as_secs_f32())
            .unwrap_or(0.0);
        let pop = ease_out_quint(time / 0.46);
        let open = ease_out_quint(self.open_t);
        let leave = self
            .leave_at
            .map(|t| (now.duration_since(t).as_secs_f32() / 0.24).clamp(0.0, 1.0))
            .unwrap_or(0.0);
        let caret_on = ((time * 1.05) % 1.0) < 0.5;
        let hide_fade = self
            .hiding_at
            .map(|t| (now.duration_since(t).as_secs_f32() / 0.18).clamp(0.0, 1.0))
            .unwrap_or(0.0);

        let (win_x, win_y, phys_w, phys_h);
        match self.style {
            OverlayStyle::HexHud => {
                let logical_size = {
                    let inputs = self.inputs(fonts, scale, time, elapsed, pop, open, leave, caret_on);
                    draw::hex_window_size(fonts, &inputs)
                };
                let w = (logical_size.0 * scale).round().max(1.0) as i32;
                let h = (logical_size.1 * scale).round().max(1.0) as i32;
                let margin = (15.0 * scale).round() as i32;
                let gap = (self.hex_gap as f32 * scale).round() as i32;
                let (wx, wy, ww, wh) = mon.work;
                win_x = wx + (ww - w) / 2;
                win_y = if self.hex_top {
                    wy + margin - gap
                } else {
                    wy + wh - h + margin - gap
                };
                phys_w = w;
                phys_h = h;
                canvas.resize(w as usize, h as usize);
                draw::advance_scope(
                    &mut self.scope,
                    0.016,
                    self.phase,
                    self.preview,
                    self.loudness,
                    time,
                    true,
                );
                let inputs = self.inputs(fonts, scale, time, elapsed, pop, open, leave, caret_on);
                draw::draw_hex_scope(
                    canvas,
                    fonts,
                    &inputs,
                    &self.scope,
                    scratch,
                    logical_size.0,
                    logical_size.1,
                );
                self.cancel_rect = None;
                self.interactive_rect = None;
            }
            OverlayStyle::HandyPill => {
                let w = (draw::HANDY_WINDOW.0 * scale).round() as i32;
                let h = (draw::HANDY_WINDOW.1 * scale).round() as i32;
                let (wx, wy, ww, wh) = mon.work;
                win_x = wx + (ww - w) / 2;
                win_y = wy + wh - h - (40.0 * scale).round() as i32;
                phys_w = w;
                phys_h = h;
                canvas.resize(w as usize, h as usize);
                let mut cancel_logical = None;
                let mut interactive_logical = None;
                let mut anim = std::mem::take(&mut self.handy_anim);
                {
                    let inputs = self.inputs(fonts, scale, time, elapsed, pop, open, leave, caret_on);
                    draw::draw_handy(
                        canvas,
                        &inputs,
                        &mut cancel_logical,
                        &mut interactive_logical,
                        &mut anim,
                        self.frame_dt,
                    );
                }
                self.handy_anim = anim;
                self.cancel_rect = cancel_logical;
                self.interactive_rect = interactive_logical;
            }
            OverlayStyle::FrostedGlassPill => {
                let w = (draw::FROSTED_WINDOW.0 * scale).round() as i32;
                let h = (draw::FROSTED_WINDOW.1 * scale).round() as i32;
                let (wx, wy, ww, wh) = mon.work;
                win_x = wx + (ww - w) / 2;
                win_y = wy + wh - h - (80.0 * scale).round() as i32;
                phys_w = w;
                phys_h = h;
                canvas.resize(w as usize, h as usize);
                let inputs = self.inputs(fonts, scale, time, elapsed, pop, open, leave, caret_on);
                draw::draw_frosted(canvas, &inputs);
                self.cancel_rect = None;
                self.interactive_rect = None;
            }
            OverlayStyle::TitaniumOrb => {
                let w = (draw::ORB_WINDOW.0 * scale).round() as i32;
                let h = (draw::ORB_WINDOW.1 * scale).round() as i32;
                let (wx, wy, ww, wh) = mon.work;
                win_x = wx + (ww - w) / 2;
                win_y = wy + wh - h - (80.0 * scale).round() as i32;
                phys_w = w;
                phys_h = h;
                canvas.resize(w as usize, h as usize);
                let inputs = self.inputs(fonts, scale, time, elapsed, pop, open, leave, caret_on);
                draw::draw_orb(canvas, &inputs);
                self.cancel_rect = None;
                self.interactive_rect = None;
            }
            OverlayStyle::None => return,
            _ => return,
        }

        if hide_fade > 0.0 {
            canvas.fade(1.0 - hide_fade);
        }
        if let Err(err) = window.present(canvas, win_x, win_y, phys_w, phys_h, true) {
            eprintln!("YouKnowASR native HUD present failed: {err}");
        }
        if hide_fade >= 1.0 {
            window.hide();
            window.set_hit_test_rect(None);
            self.visible = false;
            self.hiding_at = None;
            self.leave_at = None;
            self.preview = false;
            self.bubble_alpha = 0.0;
            self.open_t = 0.0;
            self.handy_anim.reset();
            self.scope.restart(false);
            return;
        }
        self.window_pos = (win_x, win_y);
        self.window_size = (phys_w, phys_h);
        let cancel_hit = self.cancel_rect.map(|(rx, ry, rw, rh)| {
            (
                win_x + (rx * scale).round() as i32,
                win_y + (ry * scale).round() as i32,
                (rw * scale).round() as i32,
                (rh * scale).round() as i32,
            )
        });
        window.set_cancel_rect(cancel_hit);
        let hit_rect = self.interactive_rect.map(|(rx, ry, rw, rh)| {
            (
                win_x + (rx * scale).round() as i32,
                win_y + (ry * scale).round() as i32,
                (rw * scale).round() as i32,
                (rh * scale).round() as i32,
            )
        }).or(cancel_hit);
        window.set_hit_test_rect(hit_rect);
        if leave >= 1.0 {
            window.hide();
            window.set_hit_test_rect(None);
            self.visible = false;
            self.leave_at = None;
        }
    }

    fn inputs<'a>(
        &'a self,
        fonts: &'a Fonts,
        scale: f32,
        time: f32,
        elapsed: f32,
        pop: f32,
        open: f32,
        leave: f32,
        caret_on: bool,
    ) -> RenderInputs<'a> {
        RenderInputs {
            fonts,
            scale,
            phase: self.phase,
            label: &self.label,
            show_text: self.show_text,
            committed: &self.committed,
            tentative: &self.tentative,
            hex_top: self.hex_top,
            preview: self.preview,
            level: self.level,
            loudness: self.loudness,
            time,
            elapsed,
            pop,
            open,
            leave,
            bubble_alpha: self.bubble_alpha,
            bars: &self.bars,
            spinner_angle: self.spinner_angle,
            caret_on,
            finalizing: self.finalizing,
        }
    }
}

fn run_hud(app: AppHandle, rx: Receiver<HudCommand>) {
    let mut window = match LayeredWindow::new() {
        Ok(window) => window,
        Err(err) => {
            eprintln!("YouKnowASR native HUD unavailable: {err}");
            return;
        }
    };
    let fonts = Fonts::load();
    let mut canvas = Canvas::new(1, 1);
    let mut scratch = ScopeScratch::new(draw::scope_scratch_size(2.0));
    let mut rt = HudRuntime::new();
    let mut last = Instant::now();
    loop {
        window.pump_messages();
        loop {
            match rx.try_recv() {
                Ok(cmd) => rt.handle(cmd, &mut window),
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => return,
            }
        }
        let wheel = win::take_wheel_delta();
        if wheel != 0.0 {
            rt.handy_anim.wheel += wheel;
        }
        if win::take_cancel_click() {
            let state = app.state::<Arc<AppState>>();
            let _ = crate::cancel_dictation_inner(&app, &state);
        }
        let now = Instant::now();
        let dt = now.duration_since(last).as_secs_f32().min(0.1);
        last = now;
        if rt.visible {
            rt.tick(dt, now);
            if now.duration_since(rt.last_render) >= Duration::from_millis(16) {
                rt.render(&mut window, &mut canvas, &mut scratch, &fonts, now);
                rt.last_render = now;
            }
            thread::sleep(Duration::from_millis(2));
        } else {
            thread::sleep(Duration::from_millis(15));
        }
    }
}

// ---------------------------------------------------------------------------
// Self-test frames (rendered to BMP for visual verification in CI)
// ---------------------------------------------------------------------------

fn write_bmp(path: &std::path::Path, canvas: &Canvas) -> Result<(), String> {
    let w = canvas.w;
    let h = canvas.h;
    let row_stride = (w * 3 + 3) & !3;
    let data_size = row_stride * h;
    let file_size = 54 + data_size;
    let mut out = Vec::with_capacity(file_size);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&(file_size as u32).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&54u32.to_le_bytes());
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(w as i32).to_le_bytes());
    out.extend_from_slice(&(h as i32).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(data_size as u32).to_le_bytes());
    out.extend_from_slice(&2835u32.to_le_bytes());
    out.extend_from_slice(&2835u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    // Composite premultiplied BGRA over a dark backdrop (#0f1115) for viewing.
    let bg = [0x15u8, 0x11, 0x0f]; // B, G, R
    for y in (0..h).rev() {
        let mut row = vec![0u8; row_stride];
        for x in 0..w {
            let idx = (y * w + x) * 4;
            let b = canvas.px[idx] as u32;
            let g = canvas.px[idx + 1] as u32;
            let r = canvas.px[idx + 2] as u32;
            let a = canvas.px[idx + 3] as u32;
            let inv = 255 - a;
            row[x * 3] = ((b + bg[0] as u32 * inv / 255).min(255)) as u8;
            row[x * 3 + 1] = ((g + bg[1] as u32 * inv / 255).min(255)) as u8;
            row[x * 3 + 2] = ((r + bg[2] as u32 * inv / 255).min(255)) as u8;
        }
        out.extend_from_slice(&row);
    }
    std::fs::write(path, out).map_err(|e| format!("write {}: {e}", path.display()))
}

const DEMO_BARS: [f32; 9] = [0.35, 0.55, 0.8, 0.6, 0.95, 0.7, 0.85, 0.5, 0.3];

fn demo_inputs<'a>(
    fonts: &'a Fonts,
    scale: f32,
    phase: HudPhase,
    committed: &'a str,
    tentative: &'a str,
    time: f32,
    open: f32,
) -> RenderInputs<'a> {
    RenderInputs {
        fonts,
        scale,
        phase,
        label: "Listening",
        show_text: true,
        committed,
        tentative,
        hex_top: false,
        preview: true,
        level: 0.62,
        loudness: -30.0,
        time,
        elapsed: 12.0,
        pop: 1.0,
        open,
        leave: 0.0,
        bubble_alpha: 1.0,
        bars: &DEMO_BARS,
        spinner_angle: 0.9,
        caret_on: true,
        finalizing: false,
    }
}

pub fn selftest(out_dir: &str) -> Result<String, String> {
    let dir = std::path::Path::new(out_dir);
    std::fs::create_dir_all(dir).map_err(|e| format!("create selftest dir: {e}"))?;
    let fonts = Fonts::load();
    let scale = 2.0_f32;
    let mut scratch = ScopeScratch::new(draw::scope_scratch_size(scale));
    let mut files = Vec::new();

    // Hex Dot Scope frames.
    let mut scope = draw::new_scope();
    scope.restart(false);
    let advance = |scope: &mut Scope, phase: HudPhase, seconds: f32| {
        let frames = (seconds * 60.0).round() as usize;
        for i in 0..frames {
            let time = i as f32 / 60.0;
            draw::advance_scope(scope, 1.0 / 60.0, phase, true, -30.0, time, true);
        }
    };

    // Recording frame
    advance(&mut scope, HudPhase::Recording, 1.1);
    {
        let w = (136.0 * scale) as usize;
        let h = (56.0 * scale) as usize;
        let mut canvas = Canvas::new(w, h);
        let inputs = demo_inputs(
            &fonts,
            scale,
            HudPhase::Recording, "", "", 1.1, 0.0);
        draw::draw_hex_scope(&mut canvas, &fonts, &inputs, &scope, &mut scratch, 136.0, 56.0);
        write_bmp(&dir.join("01-hex-recording.bmp"), &canvas)?;
        files.push("01-hex-recording.bmp");
    }
    // Bubble frame (long text: stable keeps the newest tail, tentative truncates)
    {
        let inputs = demo_inputs(
            &fonts,
            scale,
            HudPhase::Recording,
            "The quick brown fox jumps over the lazy dog while the newest words stay visible",
            "and the tentative words follow",
            1.1,
            0.0,
        );
        let (w, h) = draw::hex_window_size(&fonts, &inputs);
        let mut canvas = Canvas::new((w * scale) as usize, (h * scale) as usize);
        draw::draw_hex_scope(&mut canvas, &fonts, &inputs, &scope, &mut scratch, w, h);
        write_bmp(&dir.join("02-hex-bubble.bmp"), &canvas)?;
        files.push("02-hex-bubble.bmp");
    }
    // Processing frame
    advance(&mut scope, HudPhase::Processing, 0.5);
    {
        let mut canvas = Canvas::new((136.0 * scale) as usize, (56.0 * scale) as usize);
        let inputs = demo_inputs(
            &fonts,
            scale,
            HudPhase::Processing, "", "", 1.6, 0.0);
        draw::draw_hex_scope(&mut canvas, &fonts, &inputs, &scope, &mut scratch, 136.0, 56.0);
        write_bmp(&dir.join("03-hex-processing.bmp"), &canvas)?;
        files.push("03-hex-processing.bmp");
    }
    // Done frame (mid wipe)
    advance(&mut scope, HudPhase::Done, 0.12);
    {
        let mut canvas = Canvas::new((136.0 * scale) as usize, (56.0 * scale) as usize);
        let inputs = demo_inputs(
            &fonts,
            scale,
            HudPhase::Done, "", "", 1.72, 0.0);
        draw::draw_hex_scope(&mut canvas, &fonts, &inputs, &scope, &mut scratch, 136.0, 56.0);
        write_bmp(&dir.join("04-hex-done.bmp"), &canvas)?;
        files.push("04-hex-done.bmp");
    }
    // Failed frame
    let mut failed = draw::new_scope();
    failed.restart(false);
    advance(&mut failed, HudPhase::Error, 0.5);
    {
        let mut canvas = Canvas::new((136.0 * scale) as usize, (56.0 * scale) as usize);
        let inputs = demo_inputs(
            &fonts,
            scale,
            HudPhase::Error, "", "", 0.5, 0.0);
        draw::draw_hex_scope(&mut canvas, &fonts, &inputs, &failed, &mut scratch, 136.0, 56.0);
        write_bmp(&dir.join("05-hex-error.bmp"), &canvas)?;
        files.push("05-hex-error.bmp");
    }

    // Handy Pill frames (window 400x120).
    {
        let mut canvas = Canvas::new((400.0 * scale) as usize, (120.0 * scale) as usize);
        let inputs = demo_inputs(
            &fonts,
            scale,
            HudPhase::Recording, "", "", 1.0, 0.0);
        let mut cancel = None;
        let mut interactive = None;
        let mut anim = HandyAnim::default();
        draw::draw_handy(&mut canvas, &inputs, &mut cancel, &mut interactive, &mut anim, 0.0);
        write_bmp(&dir.join("06-handy-pill.bmp"), &canvas)?;
        files.push("06-handy-pill.bmp");
    }
    {
        let mut canvas = Canvas::new((400.0 * scale) as usize, (120.0 * scale) as usize);
        let inputs = demo_inputs(
            &fonts,
            scale,
            HudPhase::Recording,
            "Hello world, this is live text appearing in the Handy panel.",
            "And more words",
            1.0,
            1.0,
        );
        let mut cancel = None;
        let mut interactive = None;
        let mut anim = HandyAnim::default();
        draw::draw_handy(&mut canvas, &inputs, &mut cancel, &mut interactive, &mut anim, 0.0);
        write_bmp(&dir.join("07-handy-open.bmp"), &canvas)?;
        files.push("07-handy-open.bmp");
    }
    {
        let mut canvas = Canvas::new((400.0 * scale) as usize, (120.0 * scale) as usize);
        let inputs = demo_inputs(
            &fonts,
            scale,
            HudPhase::Processing,
            "Hello world, this is live text appearing in the Handy panel.",
            "",
            1.0,
            1.0,
        );
        let mut cancel = None;
        let mut interactive = None;
        let mut anim = HandyAnim::default();
        draw::draw_handy(&mut canvas, &inputs, &mut cancel, &mut interactive, &mut anim, 0.0);
        write_bmp(&dir.join("08-handy-working.bmp"), &canvas)?;
        files.push("08-handy-working.bmp");
    }
    // Frosted Glass Pill
    {
        let mut canvas = Canvas::new((272.0 * scale) as usize, (96.0 * scale) as usize);
        let inputs = demo_inputs(
            &fonts,
            scale,
            HudPhase::Recording, "", "", 1.0, 0.0);
        draw::draw_frosted(&mut canvas, &inputs);
        write_bmp(&dir.join("09-frosted.bmp"), &canvas)?;
        files.push("09-frosted.bmp");
    }
    // Titanium Orb
    {
        let mut canvas = Canvas::new((140.0 * scale) as usize, (140.0 * scale) as usize);
        let inputs = demo_inputs(
            &fonts,
            scale,
            HudPhase::Recording, "", "", 1.0, 0.0);
        draw::draw_orb(&mut canvas, &inputs);
        write_bmp(&dir.join("10-orb.bmp"), &canvas)?;
        files.push("10-orb.bmp");
    }
    // Persian live text (RTL shaping + fallback) in Hex bubble and Handy panel.
    {
        let inputs = demo_inputs(
            &fonts,
            scale,
            HudPhase::Recording,
            "سلام دنیا، این یک متن آزمایشی فارسی است",
            "و ادامه جمله",
            1.1,
            1.0,
        );
        let (w, h) = draw::hex_window_size(&fonts, &inputs);
        let mut canvas = Canvas::new((w * scale) as usize, (h * scale) as usize);
        draw::draw_hex_scope(&mut canvas, &fonts, &inputs, &scope, &mut scratch, w, h);
        write_bmp(&dir.join("11-hex-persian.bmp"), &canvas)?;
        files.push("11-hex-persian.bmp");
    }
    {
        let mut canvas = Canvas::new((400.0 * scale) as usize, (120.0 * scale) as usize);
        let inputs = demo_inputs(
            &fonts,
            scale,
            HudPhase::Recording,
            "سلام دنیا، این یک متن آزمایشی فارسی است که چند خطی می‌شود",
            "و ادامه جمله",
            1.0,
            1.0,
        );
        let mut cancel = None;
        let mut interactive = None;
        let mut anim = HandyAnim::default();
        draw::draw_handy(&mut canvas, &inputs, &mut cancel, &mut interactive, &mut anim, 0.0);
        write_bmp(&dir.join("12-handy-persian.bmp"), &canvas)?;
        files.push("12-handy-persian.bmp");
    }
    let _ = hex_scope::PLATE_HEIGHT;
    Ok(format!("wrote {} selftest frames to {}", files.len(), dir.display()))
}
