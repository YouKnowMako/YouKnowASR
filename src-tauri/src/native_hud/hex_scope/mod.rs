//! Dot scope simulation, ported from Hex's `rune_hud` so the native HUD
//! animates exactly like Hex's own indicator.

pub mod scope;
pub mod spring;
pub use scope::*;

pub const MAX_COLUMNS: usize = 96;
pub const MAX_ROWS: usize = 15;
pub const MAX_DOTS: usize = 1024;
pub const PLATE_HEIGHT: f32 = 26.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Processing {
    Sweep,
    #[default]
    Flow,
    Pulse,
}

impl Processing {
    pub const ALL: [Self; 3] = [Self::Sweep, Self::Flow, Self::Pulse];
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tuning {
    pub columns: f32,
    pub rows: f32,
    pub spacing: f32,
    pub width: f32,
    pub processing_width: f32,
    pub height: f32,
    pub braid_speed: f32,
    pub helix_cycles: f32,
    pub gain: f32,
    pub response: f32,
    pub release: f32,
    pub history_speed: f32,
    pub phosphor: f32,
    pub glow: f32,
    pub saturation: f32,
    pub shimmer_pass: f32,
    pub shimmer: f32,
    pub transition: f32,
    pub bounce: f32,
    pub auto_level: bool,
    pub auto_release: f32,
    pub noise_floor: f32,
    pub processing: Processing,
}

impl Default for Tuning {
    fn default() -> Self {
        Self {
            columns: 43.0,
            rows: 9.0,
            spacing: 2.6,
            width: 112.0,
            processing_width: 76.0,
            height: PLATE_HEIGHT,
            braid_speed: 1.0,
            helix_cycles: 1.6,
            gain: 1.0,
            response: 6.5,
            release: 0.15,
            history_speed: 150.0,
            phosphor: 0.6,
            glow: 1.0,
            saturation: 1.0,
            shimmer_pass: 0.55,
            shimmer: 1.0,
            transition: 0.3,
            bounce: 0.15,
            auto_level: true,
            auto_release: 3.0,
            noise_floor: -60.0,
            processing: Processing::Flow,
        }
    }
}

impl Tuning {
    pub fn columns_in(&self, room: f32, edge: f32) -> f32 {
        (((room - 2.0 * edge) / self.spacing + 1e-3).floor() + 1.0).max(1.0)
    }

    pub fn clamped(mut self) -> Self {
        let defaults = Self::default();
        self.columns = if self.columns.is_finite() {
            self.columns.clamp(11.0, MAX_COLUMNS as f32).round()
        } else {
            defaults.columns
        };
        self.rows = if self.rows.is_finite() {
            self.rows.clamp(3.0, MAX_ROWS as f32).round()
        } else {
            defaults.rows
        };
        self.spacing = if self.spacing.is_finite() {
            self.spacing.clamp(1.5, 6.0)
        } else {
            defaults.spacing
        };
        self.width = if self.width.is_finite() {
            self.width.clamp(40.0, 260.0)
        } else {
            defaults.width
        };
        self.processing_width = if self.processing_width.is_finite() {
            self.processing_width.clamp(30.0, 200.0)
        } else {
            defaults.processing_width
        };
        self.height = if self.height.is_finite() {
            self.height.clamp(16.0, 60.0)
        } else {
            defaults.height
        };
        for (value, default, lo, hi) in [
            (&mut self.braid_speed, defaults.braid_speed, 0.0, 4.0),
            (&mut self.helix_cycles, defaults.helix_cycles, 0.2, 6.0),
            (&mut self.gain, defaults.gain, 0.1, 4.0),
            (&mut self.response, defaults.response, 1.0, 30.0),
            (&mut self.release, defaults.release, 0.02, 2.0),
            (&mut self.history_speed, defaults.history_speed, 20.0, 600.0),
            (&mut self.phosphor, defaults.phosphor, 0.0, 2.0),
            (&mut self.glow, defaults.glow, 0.0, 3.0),
            (&mut self.saturation, defaults.saturation, 0.0, 2.0),
            (&mut self.shimmer_pass, defaults.shimmer_pass, 0.05, 3.0),
            (&mut self.shimmer, defaults.shimmer, 0.0, 3.0),
            (&mut self.transition, defaults.transition, 0.05, 2.0),
            (&mut self.bounce, defaults.bounce, -0.5, 0.9),
            (&mut self.auto_release, defaults.auto_release, 0.1, 30.0),
            (&mut self.noise_floor, defaults.noise_floor, -120.0, -10.0),
        ] {
            if !value.is_finite() {
                *value = default;
            }
            *value = value.clamp(lo, hi);
        }
        let max_rows = (MAX_DOTS / self.columns.max(1.0) as usize).min(MAX_ROWS);
        self.rows = self.rows.min(max_rows as f32);
        self
    }
}

pub fn fixed_level(loudness: f32) -> f32 {
    ((loudness + 40.0) / 30.0).clamp(0.0, 1.0)
}

const AUTO_MIN_SPAN: f32 = 16.0;
const AUTO_RANGE: f32 = 24.0;
const AUTO_ROOM_MARGIN: f32 = 5.0;
const AUTO_ATTACK: f32 = 0.04;
const ROOM_FALL: f32 = 0.3;
const ROOM_RISE: f32 = 6.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AutoLevel {
    peak: f32,
    room: f32,
}

impl Default for AutoLevel {
    fn default() -> Self {
        Self {
            peak: -30.0,
            room: -55.0,
        }
    }
}

impl AutoLevel {
    pub fn step(&mut self, loudness: f32, h: f32, release: f32, noise_floor: f32) -> f32 {
        let db = loudness.max(-120.0);
        let follow = |value: &mut f32, target: f32, time: f32| {
            *value += (target - *value) * (1.0 - (-h / time.max(1e-3)).exp());
        };
        let room_time = if db < self.room { ROOM_FALL } else { ROOM_RISE };
        follow(&mut self.room, db, room_time);
        let lowest = self.room.max(noise_floor) + AUTO_MIN_SPAN;
        if db > self.peak {
            follow(&mut self.peak, db, AUTO_ATTACK);
        } else {
            follow(&mut self.peak, lowest, release);
        }
        self.peak = self.peak.max(lowest);
        self.level(db, noise_floor)
    }

    pub fn level(&self, loudness: f32, noise_floor: f32) -> f32 {
        let low = (self.room.max(noise_floor) + AUTO_ROOM_MARGIN).max(self.peak - AUTO_RANGE);
        ((loudness - low) / (self.peak - low).max(1.0)).clamp(0.0, 1.0)
    }
}
