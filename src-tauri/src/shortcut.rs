use std::sync::mpsc::{self, Sender};
use std::sync::OnceLock;
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

use crate::state::AppState;

const DEBOUNCE: Duration = Duration::from_millis(30);
const RELEASE_GRACE: Duration = Duration::from_millis(50);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Activation {
    Auto,
    Hold,
    Toggle,
}

impl Activation {
    pub fn parse(value: &str) -> Self {
        match value {
            "hold" => Self::Hold,
            "toggle" => Self::Toggle,
            _ => Self::Auto,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Idle,
    Recording,
    Processing,
}

struct Hold {
    pressed_at: Instant,
    locked: bool,
}

struct PendingRelease {
    deadline: Instant,
    released_at: Instant,
    hold_threshold: Duration,
}

struct PendingPress {
    pressed_at: Instant,
    locked: bool,
}

enum Effect {
    Start,
    Stop,
}

struct State {
    stage: Stage,
    hold: Option<Hold>,
    last_press: Option<Instant>,
    pending_release: Option<PendingRelease>,
    pending_press: Option<PendingPress>,
}

impl State {
    fn new() -> Self {
        Self {
            stage: Stage::Idle,
            hold: None,
            last_press: None,
            pending_release: None,
            pending_press: None,
        }
    }

    fn is_locked(&self) -> bool {
        self.hold.as_ref().is_some_and(|h| h.locked)
            || self.pending_press.as_ref().is_some_and(|p| p.locked)
    }

    fn grace_deadline(&self) -> Option<Instant> {
        self.pending_release.as_ref().map(|p| p.deadline)
    }

    fn begin_recording(&mut self, pressed_at: Instant, locked: bool) -> Effect {
        self.stage = Stage::Recording;
        self.hold = Some(Hold { pressed_at, locked });
        Effect::Start
    }

    fn begin_processing(&mut self) -> Effect {
        self.stage = Stage::Processing;
        self.hold = None;
        Effect::Stop
    }

    fn finish_hold(&mut self, released_at: Instant, threshold: Duration) -> Option<Effect> {
        let held = self
            .hold
            .as_ref()
            .map(|h| released_at.saturating_duration_since(h.pressed_at))
            .unwrap_or(Duration::MAX);
        if held >= threshold {
            return Some(self.begin_processing());
        }
        if let Some(hold) = &mut self.hold {
            hold.locked = true;
        }
        None
    }

    fn finish_pending_hold(&mut self, released_at: Instant, threshold: Duration) {
        let Some(pending) = self.pending_press.as_mut() else {
            return;
        };
        let held = released_at.saturating_duration_since(pending.pressed_at);
        if held < threshold {
            pending.locked = true;
        } else {
            self.pending_press = None;
        }
    }

    fn on_input(
        &mut self,
        is_pressed: bool,
        mode: Activation,
        hold_threshold: Duration,
        external: bool,
        now: Instant,
    ) -> Option<Effect> {
        let hold_to_talk = mode != Activation::Toggle && !self.is_locked();
        let threshold = match mode {
            Activation::Auto => hold_threshold,
            Activation::Hold | Activation::Toggle => Duration::ZERO,
        };

        if hold_to_talk {
            if is_pressed && self.pending_release.is_some() {
                self.pending_release = None;
                return None;
            }
            let held = match self.stage {
                Stage::Recording => true,
                Stage::Processing => self.pending_press.is_some(),
                Stage::Idle => false,
            };
            if !is_pressed && held && self.pending_release.is_none() {
                self.pending_release = Some(PendingRelease {
                    deadline: now + RELEASE_GRACE,
                    released_at: now,
                    hold_threshold: threshold,
                });
                return None;
            }
        }

        if is_pressed && !external {
            if self
                .last_press
                .is_some_and(|t| now.duration_since(t) < DEBOUNCE)
            {
                return None;
            }
            self.last_press = Some(now);
        }

        if self.stage == Stage::Processing {
            if is_pressed {
                match mode {
                    Activation::Toggle => {
                        if self.pending_press.is_some() {
                            self.pending_press = None;
                        } else {
                            self.pending_press = Some(PendingPress {
                                pressed_at: now,
                                locked: true,
                            });
                        }
                    }
                    Activation::Hold | Activation::Auto => match &self.pending_press {
                        None => {
                            self.pending_press = Some(PendingPress {
                                pressed_at: now,
                                locked: false,
                            });
                        }
                        Some(p) if p.locked => {
                            self.pending_press = None;
                        }
                        Some(_) => {}
                    },
                }
            }
            return None;
        }

        if is_pressed {
            match self.stage {
                Stage::Idle => {
                    return Some(self.begin_recording(now, mode == Activation::Toggle));
                }
                Stage::Recording => {
                    if self.is_locked() || mode == Activation::Toggle {
                        return Some(self.begin_processing());
                    }
                }
                Stage::Processing => {}
            }
        } else if hold_to_talk && self.stage == Stage::Recording {
            return self.finish_hold(now, threshold);
        }
        None
    }

    fn on_grace_expired(&mut self) -> Option<Effect> {
        let pending = self.pending_release.take()?;
        match self.stage {
            Stage::Recording => self.finish_hold(pending.released_at, pending.hold_threshold),
            Stage::Processing => {
                self.finish_pending_hold(pending.released_at, pending.hold_threshold);
                None
            }
            Stage::Idle => None,
        }
    }

    fn on_processing_finished(&mut self) -> Option<Effect> {
        self.stage = Stage::Idle;
        self.hold = None;
        let pending = self.pending_press.take()?;
        Some(self.begin_recording(pending.pressed_at, pending.locked))
    }

    fn on_cancel(&mut self, recording_was_active: bool) {
        self.pending_release = None;
        self.pending_press = None;
        if self.stage != Stage::Processing && (recording_was_active || self.stage == Stage::Recording) {
            self.stage = Stage::Idle;
            self.hold = None;
        }
    }

    fn on_external_started(&mut self, now: Instant) {
        self.stage = Stage::Recording;
        self.hold = Some(Hold {
            pressed_at: now,
            locked: true,
        });
        self.pending_release = None;
        self.pending_press = None;
    }

    fn on_external_processing(&mut self) {
        self.stage = Stage::Processing;
        self.hold = None;
        self.pending_release = None;
    }

    fn on_external_idle(&mut self) {
        self.stage = Stage::Idle;
        self.hold = None;
        self.pending_release = None;
        self.pending_press = None;
    }
}

enum Command {
    Input {
        is_pressed: bool,
        mode: Activation,
        hold_threshold: Duration,
        external: bool,
        received_at: Instant,
    },
    Cancel {
        recording_was_active: bool,
    },
    ProcessingFinished,
    ExternalStarted,
    ExternalProcessing,
}

static ENGINE: OnceLock<Sender<Command>> = OnceLock::new();

fn send(cmd: Command) {
    if let Some(tx) = ENGINE.get() {
        let _ = tx.send(cmd);
    }
}

pub fn init(app: AppHandle) {
    let (tx, rx) = mpsc::channel::<Command>();
    if ENGINE.set(tx).is_err() {
        return;
    }
    let _ = thread::Builder::new()
        .name("youknowasr-shortcuts".into())
        .spawn(move || run_engine(app, rx));
}

fn run_effect(app: &AppHandle, state: &mut State, effect: Effect) {
    let app_state = app.state::<std::sync::Arc<AppState>>();
    match effect {
        Effect::Start => {
            let result = crate::start_dictation_inner(app, &app_state);
            let started = result.is_ok();
            if !started {
                state.on_external_idle();
            }
            crate::report_dictation_result(app, &app_state, result);
        }
        Effect::Stop => {
            let result = crate::stop_dictation_inner(app, &app_state);
            if result.is_err() {
                state.on_external_idle();
            }
            crate::report_dictation_result(app, &app_state, result);
        }
    }
}

fn run_engine(app: AppHandle, rx: mpsc::Receiver<Command>) {
    let mut state = State::new();
    loop {
        let cmd = if let Some(deadline) = state.grace_deadline() {
            match rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
                Ok(cmd) => cmd,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    if let Some(effect) = state.on_grace_expired() {
                        run_effect(&app, &mut state, effect);
                    }
                    continue;
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        } else {
            match rx.recv() {
                Ok(cmd) => cmd,
                Err(_) => break,
            }
        };
        match cmd {
            Command::Input {
                is_pressed,
                mode,
                hold_threshold,
                external,
                received_at,
            } => {
                if let Some(effect) =
                    state.on_input(is_pressed, mode, hold_threshold, external, received_at)
                {
                    run_effect(&app, &mut state, effect);
                }
            }
            Command::Cancel {
                recording_was_active,
            } => state.on_cancel(recording_was_active),
            Command::ProcessingFinished => {
                if let Some(effect) = state.on_processing_finished() {
                    run_effect(&app, &mut state, effect);
                }
            }
            Command::ExternalStarted => state.on_external_started(Instant::now()),
            Command::ExternalProcessing => state.on_external_processing(),
        }
    }
}

pub fn send_input(is_pressed: bool, mode: Activation, hold_threshold_ms: u64) {
    send(Command::Input {
        is_pressed,
        mode,
        hold_threshold: Duration::from_millis(hold_threshold_ms),
        external: false,
        received_at: Instant::now(),
    });
}

pub fn notify_cancel(recording_was_active: bool) {
    send(Command::Cancel {
        recording_was_active,
    });
}

pub fn processing_finished() {
    send(Command::ProcessingFinished);
}

pub fn external_started() {
    send(Command::ExternalStarted);
}

pub fn external_processing() {
    send(Command::ExternalProcessing);
}

