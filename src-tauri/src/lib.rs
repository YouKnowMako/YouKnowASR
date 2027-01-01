mod audio;
mod history;
mod kde_shortcut;
mod keys;
mod native_hud;
mod overlay_window;
mod paste;
mod paste_tx;
mod settings;
mod shortcut;
mod sound;
mod state;
mod system_audio;
mod text;
mod vocabulary;
mod wayland_paste;

use crate::history::HistoryEntry;
use crate::paste::{PasteOutcome, PasteToolReport};
use crate::settings::{AppSettings, OverlayStyle};
use crate::settings::VocabularyEntry;
use crate::sound::SoundCue;
use crate::state::{
    ActiveDictation, AppState, CatalogItemView, HistoryPlayback, SessionPhase, StatusSnapshot,
    UpdateProgressView, UpdateState,
};
use serde::Serialize;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tauri_plugin_autostart::ManagerExt as AutostartExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use tauri_plugin_opener::OpenerExt;
use youknowasr_core::download;
use youknowasr_core::ipc::LanguageModelSpec;
use youknowasr_core::pack;
use youknowasr_core::recognition::{self, TimedTranscript, TimedWord, UpdateKind};
use youknowasr_core::update;
use youknowasr_core::worker::WorkerEvent;

const TRAY_ID: &str = "youknowasr-tray";

static ICON_IDLE: &[u8] = include_bytes!("../resources/tray_idle_dark.png");
static ICON_REC: &[u8] = include_bytes!("../resources/tray_recording_dark.png");
static ICON_TRANS: &[u8] = include_bytes!("../resources/tray_transcribing_dark.png");
static ICON_WARN: &[u8] = include_bytes!("../resources/tray_idle_warning_dark.png");

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct PartialPayload {
    committed: String,
    tentative: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct FinalPayload {
    text: String,
    language: String,
    outcome: PasteOutcome,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct UpdateProgressPayload {
    downloaded: u64,
    total: u64,
    done: bool,
    error: Option<String>,
    path: Option<String>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct DownloadProgressPayload {
    id: String,
    downloaded: u64,
    total: u64,
    done: bool,
    error: Option<String>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct FileProgressPayload {
    progress: f32,
    text: Option<String>,
    words: Option<Vec<TimedWord>>,
    done: bool,
    canceled: bool,
    error: Option<String>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct PillPayload {
    mode: &'static str,
    label: String,
}

#[derive(Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct PlaybackPayload {
    id: u64,
    playing: bool,
    paused: bool,
    position_ms: u64,
    duration_ms: u64,
}

impl PlaybackPayload {
    fn stopped(id: u64) -> Self {
        Self {
            id,
            playing: false,
            paused: false,
            position_ms: 0,
            duration_ms: 0,
        }
    }
    fn paused(id: u64, position_ms: u64, duration_ms: u64) -> Self {
        Self {
            id,
            playing: false,
            paused: true,
            position_ms,
            duration_ms,
        }
    }
    fn playing(id: u64, position_ms: u64, duration_ms: u64) -> Self {
        Self {
            id,
            playing: true,
            paused: false,
            position_ms,
            duration_ms,
        }
    }
}

#[derive(Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct OverlayConfigPayload {
    style: OverlayStyle,
    language: String,
    show_overlay_text: bool,
    secondary_language: Option<String>,
    hex_top: bool,
}

fn overlay_config_from_settings(s: &AppSettings) -> OverlayConfigPayload {
    let secondary_language = if s.mixed_languages {
        s.secondary_language
            .as_deref()
            .filter(|l| !l.trim().is_empty())
            .map(str::to_string)
    } else {
        None
    };
    OverlayConfigPayload {
        style: s.overlay_style,
        language: s.language.clone(),
        show_overlay_text: s.show_overlay_text,
        secondary_language,
        hex_top: s.overlay_position == "top",
    }
}

fn play_sound(state: &AppState, cue: SoundCue) {
    let (enabled, theme, device, volume) = state
        .settings
        .lock()
        .map(|s| {
            (
                s.sound_effects,
                s.sound_theme,
                s.selected_output_device.clone(),
                s.audio_feedback_volume,
            )
        })
        .unwrap_or((true, settings::SoundTheme::default(), None, 1.0));
    if enabled {
        sound::play(cue, theme, device, volume);
    }
}

fn saved_overlay_pos(ox: Option<i32>, oy: Option<i32>) -> Option<(i32, i32)> {
    match (ox, oy) {
        // Legacy Wayland outerPosition() wrote (0, 0) on every drag; treat that sentinel as unset
        // so the overlay defaults to bottom-center / top-center instead of stuck at top-left.
        (Some(0), Some(0)) => None,
        (Some(x), Some(y)) => Some((x, y)),
        _ => None,
    }
}

fn emit_overlay_config(app: &AppHandle, state: &AppState) {
    let (cfg, ox, oy) = state
        .settings
        .lock()
        .map(|s| (overlay_config_from_settings(&s), s.overlay_x, s.overlay_y))
        .unwrap_or_else(|_| {
            (
                OverlayConfigPayload {
                    style: OverlayStyle::HexHud,
                    language: "en".into(),
                    show_overlay_text: true,
                    secondary_language: None,
                    hex_top: false,
                },
                None,
                None,
            )
        });
    let (w, h) = cfg.style.dimensions();
    if let Ok(mut sz) = state.overlay_size.lock() {
        *sz = (w, h);
    }
    native_hud::set_config(cfg.clone());
    if let Some(win) = app.get_webview_window("status_pill") {
        if cfg.style == OverlayStyle::None {
            overlay_window::hide_overlay(&win);
        } else {
            overlay_window::resize_overlay(&win, w, h);
            if !cfg.style.is_hex_fixed() {
                if let Some((x, y)) = saved_overlay_pos(ox, oy) {
                    overlay_window::move_overlay(app, &win, x, y, w, h);
                }
            }
        }
    }
    let _ = app.emit("youknowasr://overlay-config", cfg);
}

fn show_pill(app: &AppHandle, state: &AppState, mode: &'static str, label: &str) {
    state.pill_generation.fetch_add(1, Ordering::SeqCst);
    let (cfg, ox, oy) = state
        .settings
        .lock()
        .map(|s| (overlay_config_from_settings(&s), s.overlay_x, s.overlay_y))
        .unwrap_or_else(|_| {
            (
                OverlayConfigPayload {
                    style: OverlayStyle::HexHud,
                    language: "en".into(),
                    show_overlay_text: true,
                    secondary_language: None,
                    hex_top: false,
                },
                None,
                None,
            )
        });
    if cfg.style == OverlayStyle::None {
        native_hud::hide();
        return;
    }
    let (w, h) = cfg.style.dimensions();
    if let Ok(mut sz) = state.overlay_size.lock() {
        *sz = (w, h);
    }
    native_hud::set_config(cfg.clone());
    native_hud::show(mode, label);
    let _ = app.emit("youknowasr://overlay-config", cfg.clone());
    let _ = app.emit(
        "youknowasr://pill",
        PillPayload {
            mode,
            label: label.to_string(),
        },
    );
    if let Some(win) = app.get_webview_window("status_pill") {
        if cfg.style.is_hex_fixed() {
            overlay_window::show_overlay_hex(app, &win, w, h, cfg.hex_top, 24.0);
        } else {
            overlay_window::show_overlay(
                app,
                &win,
                cfg.hex_top,
                w,
                h,
                saved_overlay_pos(ox, oy),
            );
        }
    }
}

fn hide_pill_later(app: AppHandle, state: Arc<AppState>, delay_ms: u64) {
    let expected_gen = state.pill_generation.load(Ordering::SeqCst);
    thread::spawn(move || {
        thread::sleep(Duration::from_millis(delay_ms));
        if state.pill_generation.load(Ordering::SeqCst) != expected_gen {
            return;
        }
        let still_idle = state
            .phase
            .lock()
            .map(|p| *p == SessionPhase::Idle)
            .unwrap_or(true);
        if still_idle {
            native_hud::hide();
            if let Some(win) = app.get_webview_window("status_pill") {
                overlay_window::hide_overlay(&win);
            }
        }
    });
}

fn set_tray_icon(app: &AppHandle, phase: SessionPhase, warn: bool) {
    let (bytes, tip) = match (phase, warn) {
        (SessionPhase::Listening, _) => (ICON_REC, "YouKnowASR — Listening…"),
        (SessionPhase::Loading, _) => (ICON_TRANS, "YouKnowASR — Loading model…"),
        (SessionPhase::Finalizing, _) => (ICON_TRANS, "YouKnowASR — Processing…"),
        (SessionPhase::Idle, true) => (ICON_WARN, "YouKnowASR — Model missing"),
        (SessionPhase::Idle, false) => (ICON_IDLE, "YouKnowASR — Offline Voice Dictation"),
    };
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        if let Ok(img) = Image::from_bytes(bytes) {
            let _ = tray.set_icon(Some(img));
        }
        let _ = tray.set_tooltip(Some(tip));
    }
}

fn emit_status(app: &AppHandle, state: &AppState) {
    let snap = state.snapshot();
    let missing_vad = !snap.required_installed;
    set_tray_icon(app, snap.phase, missing_vad);
    let _ = app.emit("youknowasr://status", snap);
}

fn show_main_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
    }
}

#[cfg(target_os = "windows")]
fn spawn_escape_watcher(app: &AppHandle, stop: Arc<AtomicBool>) {
    let app = app.clone();
    let _ = thread::Builder::new()
        .name("youknowasr-cancel-key".into())
        .spawn(move || {
            let mut last_accel = String::new();
            let mut combo: Option<keys::KeyCombo> = None;
            let mut was_down = false;
            while !stop.load(Ordering::Relaxed) {
                let accel = app
                    .state::<Arc<AppState>>()
                    .settings
                    .lock()
                    .map(|s| s.cancel_shortcut.clone())
                    .unwrap_or_default();
                if accel != last_accel {
                    last_accel = accel;
                    combo = keys::parse_accel(&last_accel);
                    was_down = false;
                }
                if let Some(c) = combo {
                    let down = keys::is_combo_down(&c);
                    if down && !was_down {
                        let state = app.state::<Arc<AppState>>();
                        let _ = cancel_dictation_inner(&app, &state);
                        break;
                    }
                    was_down = down;
                }
                thread::sleep(Duration::from_millis(25));
            }
        });
}

#[cfg(not(target_os = "windows"))]
fn spawn_escape_watcher(_app: &AppHandle, _stop: Arc<AtomicBool>) {}

fn start_dictation_inner(app: &AppHandle, state: &AppState) -> Result<(), String> {
    let (pack_id, language, device_name, auto_lang, min_prob, mixed_languages, secondary_pack, secondary_lang) = {
        let s = state
            .settings
            .lock()
            .map_err(|_| "settings lock poisoned")?;
        let pack = s.active_pack_id.clone().ok_or_else(|| {
            "No language pack selected. Open Models to install or pick one.".to_string()
        })?;
        (
            pack,
            s.language.clone(),
            s.input_device.clone(),
            s.auto_language,
            s.min_lid_confidence,
            s.mixed_languages,
            s.secondary_pack_id.clone(),
            s.secondary_language.clone(),
        )
    };

    {
        let active = state.active.lock().map_err(|_| "active lock poisoned")?;
        if active.is_some() {
            return Err("Dictation is already active.".into());
        }
    }

    let mdir = settings::models_dir();
    let effective_lang =
        if auto_lang && state.catalog.verified_asset_path("tiny-lid", &mdir).is_ok() {
            language.clone()
        } else {
            language.clone()
        };
    let _ = min_prob;

    state
        .catalog
        .verified_language_paths(&pack_id, &effective_lang, &mdir)
        .map_err(|e| format!("Model check failed: {e}"))?;

    let (extra_models, session_lang) = resolve_mixed_models(
        app,
        &state.catalog,
        &mdir,
        &pack_id,
        &effective_lang,
        mixed_languages,
        secondary_pack.as_deref(),
        secondary_lang.as_deref(),
    );

    // The worker reports `Loading` only when it actually has to load weights, and
    // `Listening` once the session is live. Setting `Loading` here eagerly made an
    // already-loaded model flash "Loading model…" on every hotkey toggle.
    let start_res = if extra_models.is_empty() {
        state
            .worker
            .start_installed(mdir, &pack_id, &effective_lang)
    } else {
        state
            .worker
            .start_mixed_installed(mdir, &pack_id, &effective_lang, &extra_models)
    };
    let generation = match start_res {
        Ok(generation) => generation,
        Err(err) => {
            if let Ok(mut phase) = state.phase.lock() {
                *phase = SessionPhase::Idle;
            }
            show_pill(app, state, "error", "Model error");
            let st_arc = Arc::clone(app.state::<Arc<AppState>>().inner());
            hide_pill_later(app.clone(), st_arc, 1800);
            emit_status(app, state);
            return Err(format!("Could not start TinyASR worker: {err:?}"));
        }
    };

    let (tx, rx) = mpsc::sync_channel::<Vec<f32>>(64);
    let (ready_tx, ready_rx) = mpsc::sync_channel::<Result<(), String>>(1);
    let audio_stop = Arc::new(AtomicBool::new(false));
    let capture_stop = Arc::clone(&audio_stop);
    let dev_for_thread = device_name;
    thread::Builder::new()
        .name("youknowasr-audio-capture".into())
        .spawn(move || {
            let handle = match crate::audio::start_capture(dev_for_thread.as_deref(), tx) {
                Ok(h) => {
                    let _ = ready_tx.send(Ok(()));
                    h
                }
                Err(err) => {
                    let _ = ready_tx.send(Err(err));
                    return;
                }
            };
            while !capture_stop.load(Ordering::Relaxed) {
                thread::sleep(Duration::from_millis(25));
            }
            drop(handle);
        })
        .map_err(|e| format!("spawn audio capture: {e}"))?;

    match ready_rx.recv_timeout(Duration::from_secs(5)) {
        Ok(Ok(())) => {}
        Ok(Err(err)) => {
            audio_stop.store(true, Ordering::Relaxed);
            let _ = state.worker.cancel(generation);
            if let Ok(mut phase) = state.phase.lock() {
                *phase = SessionPhase::Idle;
            }
            show_pill(app, state, "error", "Mic error");
            let st_arc = Arc::clone(app.state::<Arc<AppState>>().inner());
            hide_pill_later(app.clone(), st_arc, 1800);
            emit_status(app, state);
            return Err(err);
        }
        Err(_) => {
            audio_stop.store(true, Ordering::Relaxed);
            let _ = state.worker.cancel(generation);
            if let Ok(mut phase) = state.phase.lock() {
                *phase = SessionPhase::Idle;
            }
            emit_status(app, state);
            return Err("Timed out opening microphone.".into());
        }
    }

    let recorded_audio: Arc<Mutex<Vec<f32>>> = Arc::new(Mutex::new(Vec::new()));
    let feed_stop = Arc::clone(&audio_stop);
    let worker = Arc::clone(&state.worker);
    let app_level = app.clone();
    let recorded_for_feed = Arc::clone(&recorded_audio);
    thread::Builder::new()
        .name("youknowasr-audio-feed".into())
        .spawn(move || {
            let mut last_level_emit = std::time::Instant::now();
            while !feed_stop.load(Ordering::Relaxed) {
                match rx.recv_timeout(Duration::from_millis(50)) {
                    Ok(chunk) => {
                        let sum_sq: f32 = chunk.iter().map(|s| s * s).sum();
                        let rms = (sum_sq / chunk.len().max(1) as f32).sqrt();
                        if last_level_emit.elapsed() >= Duration::from_millis(65) {
                            let norm = (rms * 5.0).clamp(0.0, 1.0);
                            let _ = app_level.emit("youknowasr://level", norm);
                            let db = 20.0 * (rms.max(1e-6)).log10();
                            let _ = app_level.emit("youknowasr://loudness", db);
                            native_hud::set_level(norm);
                            native_hud::set_loudness(db);
                            last_level_emit = std::time::Instant::now();
                        }
                        if let Ok(mut buf) = recorded_for_feed.lock() {
                            if buf.len() < 16_000 * 60 * 10 {
                                buf.extend_from_slice(&chunk);
                            }
                        }
                        let _ = worker.feed(generation, &chunk);
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                }
            }
            let _ = app_level.emit("youknowasr://level", 0.0f32);
            let _ = app_level.emit("youknowasr://loudness", -120.0f32);
            native_hud::set_level(0.0);
            native_hud::set_loudness(-120.0);
        })
        .map_err(|e| format!("spawn audio feeder: {e}"))?;

    let escape_stop = Arc::clone(&audio_stop);
    if let Ok(mut active) = state.active.lock() {
        *active = Some(ActiveDictation {
            generation,
            language: session_lang,
            cancel_requested: false,
            audio_stop,
            audio: recorded_audio,
        });
    }
    let mute = state
        .settings
        .lock()
        .map(|s| s.mute_while_recording)
        .unwrap_or(false);
    if mute {
        system_audio::mute_system_audio();
    }
    spawn_escape_watcher(app, escape_stop);
    emit_status(app, state);
    Ok(())
}

fn stop_dictation_inner(app: &AppHandle, state: &AppState) -> Result<(), String> {
    let generation = {
        let mut active = state.active.lock().map_err(|_| "active lock poisoned")?;
        let Some(sess) = active.as_mut() else {
            return Ok(());
        };
        sess.audio_stop.store(true, Ordering::Relaxed);
        sess.generation
    };
    system_audio::restore_system_audio();
    play_sound(state, SoundCue::Stop);
    if let Ok(mut phase) = state.phase.lock() {
        *phase = SessionPhase::Finalizing;
    }
    show_pill(app, state, "processing", "Processing…");
    emit_status(app, state);
    state
        .worker
        .stop(generation)
        .map_err(|e| format!("stop worker: {e:?}"))
}

fn cancel_dictation_inner(app: &AppHandle, state: &AppState) -> Result<(), String> {
    let generation = {
        let mut active = state.active.lock().map_err(|_| "active lock poisoned")?;
        let Some(sess) = active.as_mut() else {
            return Ok(());
        };
        sess.cancel_requested = true;
        sess.audio_stop.store(true, Ordering::Relaxed);
        sess.generation
    };
    system_audio::restore_system_audio();
    play_sound(state, SoundCue::Cancel);
    let _ = state.worker.cancel(generation);
    shortcut::notify_cancel(true);
    emit_status(app, state);
    Ok(())
}

fn report_dictation_result(app: &AppHandle, state: &AppState, result: Result<(), String>) {
    match result {
        Ok(()) => {
            if let Ok(mut last_error) = state.action_error.lock() {
                *last_error = None;
            }
        }
        Err(err) => {
            eprintln!("YouKnowASR dictation action failed: {err}");
            if let Ok(mut last_error) = state.action_error.lock() {
                *last_error = Some(err.clone());
            }
            show_main_window(app);
            let _ = app.emit("youknowasr://notice", err);
        }
    }
    emit_status(app, state);
}

fn toggle_dictation(app: &AppHandle) {
    let state = app.state::<Arc<AppState>>();
    let is_active = state.active.lock().map(|g| g.is_some()).unwrap_or(false);
    let result = if is_active {
        let result = stop_dictation_inner(app, &state);
        if result.is_ok() {
            shortcut::external_processing();
        }
        result
    } else {
        let result = start_dictation_inner(app, &state);
        if result.is_ok() {
            shortcut::external_started();
        }
        result
    };
    report_dictation_result(app, &state, result);
}

fn spawn_event_forwarder(app: AppHandle, state: Arc<AppState>) {
    let _ = thread::Builder::new()
        .name("youknowasr-events".into())
        .spawn(move || {
            loop {
                let Some(event) = state.worker.recv_event_timeout(Duration::from_millis(250))
                else {
                    continue;
                };
                match event {
                    WorkerEvent::Loading { .. } => {
                        if let Ok(mut p) = state.phase.lock() {
                            *p = SessionPhase::Loading;
                        }
                        show_pill(&app, &state, "loading", "Loading model…");
                        emit_status(&app, &state);
                    }
                    WorkerEvent::Listening { .. } => {
                        if let Ok(mut p) = state.phase.lock() {
                            *p = SessionPhase::Listening;
                        }
                        play_sound(&state, SoundCue::Start);
                        show_pill(&app, &state, "recording", "Listening");
                        emit_status(&app, &state);
                    }
                    WorkerEvent::Text {
                        kind,
                        committed,
                        tentative,
                        ..
                    } => {
                        let is_canceled = state
                            .active
                            .lock()
                            .ok()
                            .and_then(|g| g.as_ref().map(|a| a.cancel_requested))
                            .unwrap_or(true);
                        if !is_canceled
                            && matches!(
                                kind,
                                UpdateKind::Partial | UpdateKind::Commit | UpdateKind::Replace
                            )
                        {
                            native_hud::set_partial(&committed, &tentative);
                            let _ = app.emit(
                                "youknowasr://partial",
                                PartialPayload {
                                    committed,
                                    tentative,
                                },
                            );
                        }
                    }
                    WorkerEvent::Final { text, .. } => {
                        let (canceled, lang, recorded) = if let Ok(mut active) = state.active.lock() {
                            if let Some(sess) = active.take() {
                                sess.audio_stop.store(true, Ordering::Relaxed);
                                let samples = sess
                                    .audio
                                    .lock()
                                    .map(|buf| buf.clone())
                                    .unwrap_or_default();
                                (sess.cancel_requested, sess.language, samples)
                            } else {
                                (true, String::new(), Vec::new())
                            }
                        } else {
                            (true, String::new(), Vec::new())
                        };
                        if let Ok(mut p) = state.phase.lock() {
                            *p = SessionPhase::Idle;
                        }
                        system_audio::restore_system_audio();
                        shortcut::processing_finished();
                        emit_status(&app, &state);
                        if canceled {
                            native_hud::set_partial("", "");
                            let _ = app.emit(
                                "youknowasr://partial",
                                PartialPayload {
                                    committed: String::new(),
                                    tentative: String::new(),
                                },
                            );
                        } else {
                            let cfg = state
                                .settings
                                .lock()
                                .map(|s| {
                                    (
                                        paste::PasteConfig {
                                            method: s.paste_method,
                                            clipboard_handling: s.clipboard_handling,
                                            auto_submit: s.auto_submit,
                                            auto_submit_key: s.auto_submit_key,
                                            append_trailing_space: s.append_trailing_space,
                                        },
                                        s.history_enabled,
                                        s.keep_recordings,
                                        s.vocabulary.clone(),
                                        s.recording_retention_period.clone(),
                                        s.history_limit,
                                        s.filler_word_removal_enabled,
                                        s.custom_filler_words.clone(),
                                    )
                                })
                                .unwrap_or_else(|_| {
                                    (
                                        paste::PasteConfig::default(),
                                        false,
                                        false,
                                        Vec::new(),
                                        "preserve_limit".into(),
                                        500,
                                        true,
                                        None,
                                    )
                                });
                            let (paste_cfg, history_on, keep_recordings, vocab, retention, limit, filler, custom_fillers) = cfg;
                            let app_clone = app.clone();
                            let state_clone = Arc::clone(&state);
                            let final_text = text::clean_transcript(
                                &vocabulary::apply(&text, &vocab),
                                &lang,
                                filler,
                                &custom_fillers,
                            );
                            let final_lang = lang.clone();
                            let duration_ms =
                                ((recorded.len() as u64).saturating_mul(1000)) / 16_000;
                            let words = history::approximate_words(&final_text, duration_ms);
                            let audio_for_history = if keep_recordings && !recorded.is_empty() {
                                Some(recorded)
                            } else {
                                None
                            };
                            thread::spawn(move || {
                                let outcome = paste::insert_final_text(&final_text, &paste_cfg);
                                let _ = history::append_history(
                                    history_on,
                                    &retention,
                                    limit,
                                    &final_lang,
                                    "dictation",
                                    &final_text,
                                    &words,
                                    audio_for_history.as_deref(),
                                );
                                let done_label = if outcome.inserted {
                                    "Inserted"
                                } else if outcome.copied_to_clipboard {
                                    "Copied"
                                } else {
                                    "Ready"
                                };
                                show_pill(&app_clone, &state_clone, "done", done_label);
                                hide_pill_later(app_clone.clone(), state_clone, 420);
                                let _ = app_clone.emit(
                                    "youknowasr://final",
                                    FinalPayload {
                                        text: final_text,
                                        language: final_lang,
                                        outcome,
                                    },
                                );
                            });
                        }
                    }
                    WorkerEvent::Canceled { .. } => {
                        if let Ok(mut active) = state.active.lock() {
                            if let Some(sess) = active.take() {
                                sess.audio_stop.store(true, Ordering::Relaxed);
                            }
                        }
                        if let Ok(mut p) = state.phase.lock() {
                            *p = SessionPhase::Idle;
                        }
                        system_audio::restore_system_audio();
                        shortcut::processing_finished();
                        show_pill(&app, &state, "canceled", "Canceled");
                        hide_pill_later(app.clone(), Arc::clone(&state), 420);
                        native_hud::set_partial("", "");
                        let _ = app.emit(
                            "youknowasr://partial",
                            PartialPayload {
                                committed: String::new(),
                                tentative: String::new(),
                            },
                        );
                        emit_status(&app, &state);
                    }
                    WorkerEvent::Error { message, .. } => {
                        if let Ok(mut active) = state.active.lock() {
                            if let Some(sess) = active.take() {
                                sess.audio_stop.store(true, Ordering::Relaxed);
                            }
                        }
                        if let Ok(mut p) = state.phase.lock() {
                            *p = SessionPhase::Idle;
                        }
                        system_audio::restore_system_audio();
                        shortcut::processing_finished();
                        show_pill(&app, &state, "error", "Error");
                        hide_pill_later(app.clone(), Arc::clone(&state), 1800);
                        native_hud::set_partial("", "");
                        let _ = app.emit("youknowasr://notice", message);
                        emit_status(&app, &state);
                    }
                    WorkerEvent::Unloaded => {
                        emit_status(&app, &state);
                    }
                }
            }
        });
}

fn normalize_shortcut(shortcut_str: &str) -> String {
    shortcut_str
        .split('+')
        .map(|part| match part.trim().to_ascii_lowercase().as_str() {
            "meta" | "win" | "windows" | "os" => "Super".to_string(),
            "control" => "Ctrl".to_string(),
            _ => part.trim().to_string(),
        })
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("+")
}

static HANDY_KEYS_STOP: Mutex<Option<Arc<AtomicBool>>> = Mutex::new(None);

fn stop_handy_keys() {
    if let Ok(mut guard) = HANDY_KEYS_STOP.lock() {
        if let Some(flag) = guard.take() {
            flag.store(true, Ordering::Relaxed);
        }
    }
}

fn register_tauri_shortcut(app: &AppHandle, normalized: &str) -> Result<(), String> {
    let gs = app.global_shortcut();
    gs.on_shortcut(normalized, |app, _shortcut, event| {
        let (mode, threshold) = app
            .state::<Arc<AppState>>()
            .settings
            .lock()
            .map(|s| (s.shortcut_mode.clone(), s.hold_threshold_ms))
            .unwrap_or_else(|_| ("auto".into(), 300));
        let pressed = event.state() == ShortcutState::Pressed;
        shortcut::send_input(pressed, shortcut::Activation::parse(&mode), threshold);
    })
    .map_err(|e| format!("register shortcut '{normalized}': {e}"))
}

#[cfg(target_os = "windows")]
fn register_handy_keys_shortcut(app: &AppHandle, normalized: &str) -> Result<(), String> {
    let combo = keys::parse_accel(normalized)
        .ok_or_else(|| format!("Shortcut '{normalized}' is not supported by Handy keys"))?;
    stop_handy_keys();
    let stop = Arc::new(AtomicBool::new(false));
    if let Ok(mut guard) = HANDY_KEYS_STOP.lock() {
        *guard = Some(Arc::clone(&stop));
    }
    let app = app.clone();
    thread::Builder::new()
        .name("youknowasr-handy-keys".into())
        .spawn(move || {
            let mut was_down = false;
            while !stop.load(Ordering::Relaxed) {
                let down = keys::is_combo_down(&combo);
                if down != was_down {
                    let (mode, threshold) = app
                        .state::<Arc<AppState>>()
                        .settings
                        .lock()
                        .map(|s| (s.shortcut_mode.clone(), s.hold_threshold_ms))
                        .unwrap_or_else(|_| ("auto".into(), 300));
                    shortcut::send_input(down, shortcut::Activation::parse(&mode), threshold);
                    was_down = down;
                }
                thread::sleep(Duration::from_millis(10));
            }
        })
        .map_err(|e| format!("spawn Handy keys shortcut: {e}"))?;
    Ok(())
}

fn register_shortcut(
    app: &AppHandle,
    shortcut_str: &str,
    keyboard_impl: &str,
) -> Result<(), String> {
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    stop_handy_keys();
    let normalized = normalize_shortcut(shortcut_str);
    if kde_shortcut::is_kde_plasma() {
        return kde_shortcut::sync_shortcut(&normalized).map(|_| ());
    }
    if normalized.is_empty() {
        return Ok(());
    }
    #[cfg(target_os = "windows")]
    {
        if keyboard_impl == "handy_keys" {
            return register_handy_keys_shortcut(app, &normalized);
        }
    }
    register_tauri_shortcut(app, &normalized)
}

fn record_shortcut_state(state: &AppState, active: bool, error: Option<String>) {
    if let Ok(mut registered) = state.shortcut_active.lock() {
        *registered = active;
    }
    if let Ok(mut last_error) = state.shortcut_error.lock() {
        *last_error = error;
    }
}

#[tauri::command]
fn install_wayland_toggle_entry() -> Result<String, String> {
    kde_shortcut::write_toggle_entry()
}

#[tauri::command]
fn get_overlay_config(state: State<'_, Arc<AppState>>) -> OverlayConfigPayload {
    state
        .settings
        .lock()
        .map(|s| overlay_config_from_settings(&s))
        .unwrap_or(OverlayConfigPayload {
            style: OverlayStyle::HexHud,
            language: "en".into(),
            show_overlay_text: true,
            secondary_language: None,
            hex_top: false,
        })
}

#[tauri::command]
fn resize_overlay(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    width: f64,
    height: f64,
) -> Result<(), String> {
    if !width.is_finite() || !height.is_finite() {
        return Err("invalid overlay dimensions".into());
    }
    let w = width.clamp(1.0, 720.0);
    let h = height.clamp(1.0, 600.0);
    if let Ok(mut sz) = state.overlay_size.lock() {
        *sz = (w, h);
    }
    if let Some(win) = app.get_webview_window("status_pill") {
        overlay_window::resize_overlay(&win, w, h);
    }
    Ok(())
}

#[tauri::command]
fn move_overlay(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    x: i32,
    y: i32,
    save: Option<bool>,
) -> Result<(i32, i32), String> {
    let (w, h) = state.overlay_size.lock().map(|sz| *sz).unwrap_or((268.0, 96.0));
    let (final_x, final_y) = if let Some(win) = app.get_webview_window("status_pill") {
        overlay_window::move_overlay(&app, &win, x, y, w, h);
        overlay_window::current_position()
    } else {
        (x, y)
    };
    let mut guard = state
        .settings
        .lock()
        .map_err(|_| "settings lock poisoned")?;
    guard.overlay_x = Some(final_x);
    guard.overlay_y = Some(final_y);
    if save.unwrap_or(true) {
        settings::save_settings(&guard)?;
    }
    Ok((final_x, final_y))
}

#[tauri::command]
fn move_overlay_by(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    dx: i32,
    dy: i32,
) -> Result<(i32, i32), String> {
    let (w, h) = state.overlay_size.lock().map(|sz| *sz).unwrap_or((268.0, 96.0));
    let (final_x, final_y) = if let Some(win) = app.get_webview_window("status_pill") {
        overlay_window::move_overlay_by(&app, &win, dx, dy, w, h)
    } else {
        overlay_window::current_position()
    };
    if let Ok(mut guard) = state.settings.lock() {
        guard.overlay_x = Some(final_x);
        guard.overlay_y = Some(final_y);
    }
    Ok((final_x, final_y))
}

#[tauri::command]
fn set_overlay_input_region(
    app: AppHandle,
    rect: Option<(i32, i32, i32, i32)>,
) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("status_pill") {
        overlay_window::set_input_region(&win, rect);
    }
    Ok(())
}

#[tauri::command]
fn save_overlay_position(state: State<'_, Arc<AppState>>, x: i32, y: i32) -> Result<(), String> {
    let mut guard = state
        .settings
        .lock()
        .map_err(|_| "settings lock poisoned")?;
    guard.overlay_x = Some(x);
    guard.overlay_y = Some(y);
    settings::save_settings(&guard)
}

#[tauri::command]
fn preview_overlay(app: AppHandle, state: State<'_, Arc<AppState>>) {
    native_hud::set_preview(true);
    show_pill(&app, &state, "recording", "Listening");
    native_hud::set_partial("Drag to position — ", "live text appears here…");
    let _ = app.emit(
        "youknowasr://partial",
        PartialPayload {
            committed: "Drag to position — ".into(),
            tentative: "live text appears here…".into(),
        },
    );
    let _ = app.emit("youknowasr://level", 0.65f32);
    native_hud::set_level(0.65);
    let app_clone = app.clone();
    let st_arc = Arc::clone(state.inner());
    hide_pill_later(app_clone, st_arc, 6000);
}

#[tauri::command]
fn enable_wayland_autopaste() -> Result<(), String> {
    wayland_paste::connect_portal()
}

// ---------------------------------------------------------------------------
// IPC Commands
// ---------------------------------------------------------------------------

#[tauri::command]
fn set_shortcut_paused(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    paused: bool,
) -> Result<(), String> {
    let (shortcut, keyboard_impl) = state
        .settings
        .lock()
        .map(|s| (s.shortcut.clone(), s.keyboard_implementation.clone()))
        .unwrap_or_else(|_| (String::new(), "tauri".into()));
    let result = if kde_shortcut::is_kde_plasma() {
        kde_shortcut::set_paused(paused, &shortcut).map(|_| ())
    } else if paused {
        let _ = app.global_shortcut().unregister_all();
        stop_handy_keys();
        Ok(())
    } else {
        register_shortcut(&app, &shortcut, &keyboard_impl)
    };
    match &result {
        Ok(()) => record_shortcut_state(&state, !paused && !shortcut.trim().is_empty(), None),
        Err(err) => record_shortcut_state(&state, false, Some(err.clone())),
    }
    emit_status(&app, &state);
    result
}

#[tauri::command]
fn get_status(state: State<'_, Arc<AppState>>) -> StatusSnapshot {
    state.snapshot()
}

#[tauri::command]
fn get_settings(state: State<'_, Arc<AppState>>) -> AppSettings {
    state.settings.lock().map(|g| g.clone()).unwrap_or_default()
}

#[tauri::command]
fn update_settings(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    mut next: AppSettings,
) -> Result<AppSettings, String> {
    next.threads = next.threads.clamp(1, 16);
    next.min_lid_confidence = next.min_lid_confidence.clamp(0.1, 0.99);
    next.history_limit = next.history_limit.clamp(1, 10_000);
    next.audio_feedback_volume = next.audio_feedback_volume.clamp(0.0, 1.0);
    next.hold_threshold_ms = next.hold_threshold_ms.clamp(50, 2000);
    if !matches!(
        next.recording_retention_period.as_str(),
        "never" | "preserve_limit" | "days3" | "weeks2" | "months3"
    ) {
        next.recording_retention_period = "preserve_limit".into();
    }
    if !matches!(next.shortcut_mode.as_str(), "auto" | "hold" | "toggle") {
        next.shortcut_mode = "auto".into();
    }
    if !matches!(next.overlay_position.as_str(), "bottom" | "top") {
        next.overlay_position = "bottom".into();
    }
    if !matches!(next.keyboard_implementation.as_str(), "tauri" | "handy_keys") {
        next.keyboard_implementation = "tauri".into();
    }
    if !matches!(
        next.model_unload_timeout.as_str(),
        "never" | "immediately" | "min1" | "min2" | "min5" | "min10" | "min15" | "hour1"
    ) {
        next.model_unload_timeout = "min1".into();
    }
    next.idle_unload_secs = settings::model_unload_duration(&next.model_unload_timeout)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if next.compute_device.trim().is_empty() {
        next.compute_device = settings::default_compute_device();
    }
    if next.app_language.trim().is_empty() {
        next.app_language = "en".into();
    }
    if next.mixed_languages {
        if let Some(pack) = next
            .active_pack_id
            .as_deref()
            .and_then(|id| state.catalog.packs.iter().find(|p| p.id == id))
        {
            let primary = next.language.clone();
            let sec_pack_missing = next
                .secondary_pack_id
                .as_deref()
                .map(|s| s.trim().is_empty())
                .unwrap_or(true);
            let sec_pack_same = next.secondary_pack_id.as_deref() == Some(pack.id.as_str());
            let sec_lang_missing = next
                .secondary_language
                .as_deref()
                .map(|s| s.trim().is_empty())
                .unwrap_or(true);
            let sec_lang_same = next
                .secondary_language
                .as_deref()
                .is_some_and(|l| l.eq_ignore_ascii_case(&primary));
            if sec_lang_missing || sec_lang_same || (sec_pack_missing && pack.languages.len() > 1) {
                if let Some(other) = pack
                    .languages
                    .iter()
                    .find(|l| !l.eq_ignore_ascii_case(&primary))
                {
                    if sec_pack_missing || sec_pack_same || sec_lang_same {
                        next.secondary_pack_id = Some(pack.id.clone());
                        next.secondary_language = Some(other.clone());
                    }
                }
            }
        }
    }
    let io_guard = state
        .settings_io
        .lock()
        .map_err(|_| "settings lock poisoned".to_string())?;
    let prev = state.settings.lock().map(|s| s.clone()).unwrap_or_default();
    let prev_shortcut = prev.shortcut.clone();
    if next.shortcut != prev_shortcut
        || next.keyboard_implementation != prev.keyboard_implementation
    {
        if let Err(err) = register_shortcut(&app, &next.shortcut, &next.keyboard_implementation) {
            let restored = register_shortcut(
                &app,
                &prev_shortcut,
                &prev.keyboard_implementation,
            )
            .is_ok();
            record_shortcut_state(
                &state,
                restored && !prev_shortcut.trim().is_empty(),
                Some(err.clone()),
            );
            drop(io_guard);
            emit_status(&app, &state);
            return Err(err);
        }
        record_shortcut_state(&state, !next.shortcut.trim().is_empty(), None);
    }
    if next.autostart != prev.autostart {
        if next.autostart {
            let _ = app.autolaunch().enable();
        } else {
            let _ = app.autolaunch().disable();
        }
    }
    if next.model_unload_timeout != prev.model_unload_timeout {
        let timeout = settings::model_unload_duration(&next.model_unload_timeout);
        state.worker.set_idle_timeout(timeout);
        if timeout == Some(Duration::ZERO) {
            let idle = state
                .active
                .lock()
                .map(|active| active.is_none())
                .unwrap_or(false);
            if idle {
                let _ = state.worker.unload_now();
            }
        }
    }
    if next.history_limit != prev.history_limit
        || next.recording_retention_period != prev.recording_retention_period
    {
        history::prune_history(&next.recording_retention_period, next.history_limit);
    }
    if next.show_tray_icon != prev.show_tray_icon {
        if let Some(tray) = app.tray_by_id(TRAY_ID) {
            let _ = tray.set_visible(next.show_tray_icon);
        }
    }
    if next.threads != prev.threads || next.low_cpu != prev.low_cpu {
        state.worker.set_compute(next.threads, next.low_cpu);
        recognition::set_decode_threads(next.threads);
        let idle = state
            .active
            .lock()
            .map(|active| active.is_none())
            .unwrap_or(false);
        if idle {
            let _ = state.worker.unload_now();
        }
    }
    settings::save_settings(&next)?;
    let overlay_changed = overlay_config_from_settings(&prev)
        != overlay_config_from_settings(&next)
        || prev.overlay_x != next.overlay_x
        || prev.overlay_y != next.overlay_y;
    let channel_changed = next.update_channel != prev.update_channel;
    if let Ok(mut guard) = state.settings.lock() {
        *guard = next.clone();
    }
    drop(io_guard);
    if overlay_changed {
        emit_overlay_config(&app, &state);
    }
    if channel_changed {
        if let Ok(mut us) = state.update_state.lock() {
            us.channel = next.update_channel.clone();
            us.info = None;
            us.progress = None;
            us.ready = false;
            us.path = None;
            us.error = None;
            us.downloading = false;
        }
        emit_update_state(&app, &state);
    }
    emit_status(&app, &state);
    Ok(next)
}

#[tauri::command]
fn list_devices() -> Vec<String> {
    crate::audio::list_input_devices()
}

#[tauri::command]
fn list_output_devices() -> Vec<String> {
    crate::audio::list_output_devices()
}

#[tauri::command]
fn start_dictation(app: AppHandle, state: State<'_, Arc<AppState>>) -> Result<(), String> {
    let result = start_dictation_inner(&app, &state);
    if result.is_ok() {
        shortcut::external_started();
    }
    result
}

#[tauri::command]
fn stop_dictation(app: AppHandle, state: State<'_, Arc<AppState>>) -> Result<(), String> {
    let result = stop_dictation_inner(&app, &state);
    if result.is_ok() {
        shortcut::external_processing();
    }
    result
}

#[tauri::command]
fn cancel_dictation(app: AppHandle, state: State<'_, Arc<AppState>>) -> Result<(), String> {
    cancel_dictation_inner(&app, &state)
}

#[tauri::command]
fn unload_worker(app: AppHandle, state: State<'_, Arc<AppState>>) -> Result<(), String> {
    state
        .worker
        .unload_now()
        .map_err(|e| format!("unload worker: {e:?}"))?;
    emit_status(&app, &state);
    Ok(())
}

#[tauri::command]
fn list_catalog(state: State<'_, Arc<AppState>>) -> Vec<CatalogItemView> {
    state.catalog_view()
}

#[tauri::command]
fn download_asset(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    id: String,
) -> Result<(), String> {
    spawn_asset_download(app, Arc::clone(&state), id)
}

fn spawn_asset_download(app: AppHandle, state: Arc<AppState>, id: String) -> Result<(), String> {
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut map = state
            .download_cancels
            .lock()
            .map_err(|_| "download lock poisoned")?;
        if map.contains_key(&id) {
            return Err("Download already in progress.".into());
        }
        map.insert(id.clone(), Arc::clone(&cancel));
    }
    let st = Arc::clone(&state);
    thread::spawn(move || {
        let mdir = settings::models_dir();
        let entry = st.catalog.find_entry(&id);
        let total_hint = entry.as_ref().map(|e| e.bytes).unwrap_or(0);
        let app_prog = app.clone();
        let id_prog = id.clone();
        let res =
            download::download_official(&st.catalog, &id, &mdir, &cancel, move |done, total| {
                let _ = app_prog.emit(
                    "youknowasr://download-progress",
                    DownloadProgressPayload {
                        id: id_prog.clone(),
                        downloaded: done,
                        total: if total > 0 { total } else { total_hint },
                        done: false,
                        error: None,
                    },
                );
            });
        let outcome = match res {
            Ok(compressed_path) => {
                // Install & verify into uncompressed runtime file + atomic receipt.
                let install_res = if let Some(asset) = st
                    .catalog
                    .required_assets
                    .iter()
                    .chain(st.catalog.optional_assets.iter())
                    .find(|a| a.id == id)
                {
                    pack::install_asset(&compressed_path, &mdir, asset, &st.catalog.model_revision)
                } else if let Some(p) = st.catalog.packs.iter().find(|p| p.id == id) {
                    pack::install_pack(&compressed_path, &mdir, p, &st.catalog.model_revision)
                } else {
                    Err(pack::InstallError::InvalidName)
                };
                match install_res {
                    Ok(_) => {
                        let _ = std::fs::remove_file(&compressed_path);
                        Ok(())
                    }
                    Err(e) => Err(e.to_string()),
                }
            }
            Err(e) => Err(e.to_string()),
        };
        if let Ok(mut map) = st.download_cancels.lock() {
            map.remove(&id);
        }
        let _ = app.emit(
            "youknowasr://download-progress",
            DownloadProgressPayload {
                id,
                downloaded: total_hint,
                total: total_hint,
                done: true,
                error: outcome.err(),
            },
        );
        emit_status(&app, &st);
    });
    Ok(())
}

/// Downloads any missing required companion assets (VAD, language ID, paragraphing)
/// in the background so the user never has to manage them in the Models list.
fn auto_provision_required(app: AppHandle, state: Arc<AppState>) {
    let mdir = settings::models_dir();
    let missing: Vec<String> = state
        .catalog
        .required_assets
        .iter()
        .filter(|asset| state.catalog.verified_asset_path(&asset.id, &mdir).is_err())
        .map(|asset| asset.id.clone())
        .collect();
    if missing.is_empty() {
        return;
    }
    thread::spawn(move || {
        for id in missing {
            let mdir = settings::models_dir();
            if state.catalog.verified_asset_path(&id, &mdir).is_ok() {
                continue;
            }
            let _ = spawn_asset_download(app.clone(), Arc::clone(&state), id);
        }
    });
}

#[tauri::command]
fn cancel_download(state: State<'_, Arc<AppState>>, id: String) {
    if let Ok(map) = state.download_cancels.lock() {
        if let Some(flag) = map.get(&id) {
            flag.store(true, Ordering::Relaxed);
        }
    }
}

#[tauri::command]
fn delete_asset(app: AppHandle, state: State<'_, Arc<AppState>>, id: String) -> Result<(), String> {
    let mdir = settings::models_dir();
    let entry = state
        .catalog
        .find_entry(&id)
        .ok_or_else(|| "Unknown asset.".to_string())?;
    let unpacked = entry.filename.strip_suffix(".gz").unwrap_or(entry.filename);
    let target = mdir.join(unpacked);
    let receipt = pack::receipt_path(&target);
    if target.exists() {
        std::fs::remove_file(&target).map_err(|e| format!("remove {}: {e}", target.display()))?;
    }
    if receipt.exists() {
        let _ = std::fs::remove_file(&receipt);
    }
    emit_status(&app, &state);
    Ok(())
}

#[tauri::command]
fn import_local_file(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    id: String,
    source_path: String,
) -> Result<(), String> {
    let mdir = settings::models_dir();
    let src = Path::new(&source_path);
    if let Some(asset) = state
        .catalog
        .required_assets
        .iter()
        .chain(state.catalog.optional_assets.iter())
        .find(|a| a.id == id)
    {
        pack::install_asset(src, &mdir, asset, &state.catalog.model_revision)
            .map_err(|e| e.to_string())?;
    } else if let Some(p) = state.catalog.packs.iter().find(|p| p.id == id) {
        pack::install_pack(src, &mdir, p, &state.catalog.model_revision)
            .map_err(|e| e.to_string())?;
    } else {
        return Err(format!("Unknown TinyASR asset: {id}"));
    }
    emit_status(&app, &state);
    Ok(())
}

fn other_language_in_pack(
    catalog: &youknowasr_core::catalog::Catalog,
    pack_id: &str,
    primary_lang: &str,
) -> Option<String> {
    let pack = catalog.packs.iter().find(|p| p.id == pack_id)?;
    pack.languages
        .iter()
        .find(|l| !l.eq_ignore_ascii_case(primary_lang))
        .cloned()
}

#[allow(clippy::too_many_arguments)]
fn resolve_mixed_models(
    app: &AppHandle,
    catalog: &youknowasr_core::catalog::Catalog,
    mdir: &Path,
    primary_pack: &str,
    primary_lang: &str,
    mixed_enabled: bool,
    secondary_pack: Option<&str>,
    secondary_lang: Option<&str>,
) -> (Vec<LanguageModelSpec>, String) {
    if !mixed_enabled {
        return (Vec::new(), primary_lang.to_string());
    }
    let mut sec_pack = secondary_pack
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(str::to_string);
    let mut sec_lang = secondary_lang
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_string);
    if sec_lang.is_none() {
        let pack_id = sec_pack.as_deref().unwrap_or(primary_pack);
        if let Some(other) = other_language_in_pack(catalog, pack_id, primary_lang) {
            sec_pack = Some(pack_id.to_string());
            sec_lang = Some(other);
        }
    }
    if sec_lang
        .as_deref()
        .is_some_and(|l| l.eq_ignore_ascii_case(primary_lang))
    {
        let pack_id = sec_pack.clone().unwrap_or_else(|| primary_pack.to_string());
        if let Some(other) = other_language_in_pack(catalog, &pack_id, primary_lang) {
            sec_lang = Some(other);
        } else if let Some(other) = other_language_in_pack(catalog, primary_pack, primary_lang) {
            sec_pack = Some(primary_pack.to_string());
            sec_lang = Some(other);
        } else {
            return (Vec::new(), primary_lang.to_string());
        }
    }
    if sec_pack.is_none() {
        if let Some(lang) = sec_lang.as_deref() {
            let in_primary = catalog
                .packs
                .iter()
                .find(|p| p.id == primary_pack)
                .is_some_and(|p| p.languages.iter().any(|l| l.eq_ignore_ascii_case(lang)));
            if in_primary {
                sec_pack = Some(primary_pack.to_string());
            } else if let Some(pack) = catalog
                .packs
                .iter()
                .find(|p| p.languages.iter().any(|l| l.eq_ignore_ascii_case(lang)))
            {
                sec_pack = Some(pack.id.clone());
            }
        }
    }
    let (Some(sec_pack), Some(sec_lang)) = (sec_pack, sec_lang) else {
        return (Vec::new(), primary_lang.to_string());
    };
    if sec_lang.eq_ignore_ascii_case(primary_lang) {
        return (Vec::new(), primary_lang.to_string());
    }
    if catalog.verified_asset_path("tiny-lid", mdir).is_err() {
        let _ = app.emit(
            "youknowasr://notice",
            format!(
                "The language detector component is still installing; using {primary_lang} for now."
            ),
        );
        return (Vec::new(), primary_lang.to_string());
    }
    if let Err(err) = catalog.verified_language_paths(&sec_pack, &sec_lang, mdir) {
        let _ = app.emit(
            "youknowasr://notice",
            format!(
                "Mixed-language second pack {sec_pack} ({sec_lang}) unavailable ({err}); continuing with {primary_lang}."
            ),
        );
        return (Vec::new(), primary_lang.to_string());
    }
    (
        vec![LanguageModelSpec {
            pack_id: sec_pack,
            lang: sec_lang.clone(),
        }],
        format!("{primary_lang}+{sec_lang}"),
    )
}

#[tauri::command]
fn transcribe_file(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    path: String,
) -> Result<(), String> {
    let (pack_id, language, auto_lang, min_prob, history_on, retention, history_limit, filler, custom_fillers, mixed_languages, secondary_pack, secondary_lang) = {
        let s = state
            .settings
            .lock()
            .map_err(|_| "settings lock poisoned")?;
        let pack = s
            .active_pack_id
            .clone()
            .ok_or_else(|| "Select a language pack first.".to_string())?;
        (
            pack,
            s.language.clone(),
            s.auto_language,
            s.min_lid_confidence,
            s.history_enabled,
            s.recording_retention_period.clone(),
            s.history_limit,
            s.filler_word_removal_enabled,
            s.custom_filler_words.clone(),
            s.mixed_languages,
            s.secondary_pack_id.clone(),
            s.secondary_language.clone(),
        )
    };
    let mdir = settings::models_dir();
    let (model, vad) = state
        .catalog
        .verified_language_paths(&pack_id, &language, &mdir)
        .map_err(|e| format!("Model verification failed: {e}"))?;

    let (extra_models, mixed_label) = resolve_mixed_models(
        &app,
        &state.catalog,
        &mdir,
        &pack_id,
        &language,
        mixed_languages,
        secondary_pack.as_deref(),
        secondary_lang.as_deref(),
    );

    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut fc = state.file_cancel.lock().map_err(|_| "file lock poisoned")?;
        *fc = Some(Arc::clone(&cancel));
    }

    let st = Arc::clone(&state);
    thread::spawn(move || {
        let pcm = match crate::audio::load_wav_16k_mono(Path::new(&path)) {
            Ok(p) => p,
            Err(err) => {
                let _ = app.emit(
                    "youknowasr://file-progress",
                    FileProgressPayload {
                        progress: 0.0,
                        text: None,
                        words: None,
                        done: true,
                        canceled: false,
                        error: Some(err),
                    },
                );
                return;
            }
        };
        let total = pcm.len();
        let app_p = app.clone();
        let chunks: Vec<Vec<f32>> = pcm.chunks(16_000).map(Vec::from).collect();
        let (res, resolved_lang) = if !extra_models.is_empty() {
            let r = recognition::decode_file_mixed_installed_with_progress(
                &st.catalog,
                &mdir,
                &pack_id,
                &language,
                &extra_models,
                chunks,
                total,
                Some(&cancel),
                |progress| {
                    let _ = app_p.emit(
                        "youknowasr://file-progress",
                        FileProgressPayload {
                            progress,
                            text: None,
                            words: None,
                            done: false,
                            canceled: false,
                            error: None,
                        },
                    );
                },
            );
            (
                r.map(|text| TimedTranscript {
                    text,
                    words: Vec::new(),
                }),
                mixed_label,
            )
        } else {
            let mut resolved_lang = language.clone();
            let mut resolved_model = model;
            if auto_lang && st.catalog.verified_asset_path("tiny-lid", &mdir).is_ok() {
                let probe_len = pcm.len().min(30 * 16_000);
                if probe_len > 0 {
                    if let Ok(Some((detected, _conf))) = recognition::detect_installed_language(
                        &st.catalog,
                        &mdir,
                        &pcm[..probe_len],
                        min_prob,
                    ) {
                        if let Some(p) = st.catalog.packs.iter().find(|p| {
                            p.languages
                                .iter()
                                .any(|l| l.eq_ignore_ascii_case(&detected))
                        }) {
                            if let Ok((dm, _)) =
                                st.catalog.verified_language_paths(&p.id, &detected, &mdir)
                            {
                                resolved_lang = detected;
                                resolved_model = dm;
                            }
                        }
                    }
                }
            }
            let r = recognition::decode_file_timed_with_progress(
                &resolved_model,
                &vad,
                &resolved_lang,
                chunks,
                total,
                Some(&cancel),
                |progress| {
                    let _ = app_p.emit(
                        "youknowasr://file-progress",
                        FileProgressPayload {
                            progress,
                            text: None,
                            words: None,
                            done: false,
                            canceled: false,
                            error: None,
                        },
                    );
                },
            );
            (r, resolved_lang)
        };
        if let Ok(mut fc) = st.file_cancel.lock() {
            *fc = None;
        }
        match res {
            Ok(transcript) => {
                let vocab: Vec<VocabularyEntry> = st
                    .settings
                    .lock()
                    .map(|s| s.vocabulary.clone())
                    .unwrap_or_default();
                let text = text::clean_transcript(
                    &vocabulary::apply(&transcript.text, &vocab),
                    &resolved_lang,
                    filler,
                    &custom_fillers,
                );
                let duration_ms = ((total as u64).saturating_mul(1000)) / 16_000;
                let words = if text == transcript.text && !transcript.words.is_empty() {
                    transcript.words
                } else {
                    history::approximate_words(&text, duration_ms)
                };
                let _ = history::append_history(
                    history_on,
                    &retention,
                    history_limit,
                    &resolved_lang,
                    "file",
                    &text,
                    &words,
                    None,
                );
                let _ = app.emit(
                    "youknowasr://file-progress",
                    FileProgressPayload {
                        progress: 1.0,
                        text: Some(text),
                        words: Some(words),
                        done: true,
                        canceled: false,
                        error: None,
                    },
                );
            }
            Err(recognition::DecodeError::Canceled) => {
                let _ = app.emit(
                    "youknowasr://file-progress",
                    FileProgressPayload {
                        progress: 0.0,
                        text: None,
                        words: None,
                        done: true,
                        canceled: true,
                        error: None,
                    },
                );
            }
            Err(err) => {
                let _ = app.emit(
                    "youknowasr://file-progress",
                    FileProgressPayload {
                        progress: 0.0,
                        text: None,
                        words: None,
                        done: true,
                        canceled: false,
                        error: Some(err.to_string()),
                    },
                );
            }
        }
    });
    Ok(())
}

#[tauri::command]
fn cancel_file_job(state: State<'_, Arc<AppState>>) {
    if let Ok(fc) = state.file_cancel.lock() {
        if let Some(flag) = fc.as_ref() {
            flag.store(true, Ordering::Relaxed);
        }
    }
}

#[tauri::command]
fn list_history(state: State<'_, Arc<AppState>>) -> Vec<HistoryEntry> {
    let (on, retention, limit) = state
        .settings
        .lock()
        .map(|s| {
            (
                s.history_enabled,
                s.recording_retention_period.clone(),
                s.history_limit,
            )
        })
        .unwrap_or((false, "preserve_limit".into(), 500));
    if !on {
        return Vec::new();
    }
    history::prune_history(&retention, limit);
    history::load_history()
}

#[tauri::command]
fn clear_history(app: AppHandle, state: State<'_, Arc<AppState>>) -> Result<(), String> {
    if let Ok(mut guard) = state.history_playback.lock() {
        if let Some(current) = guard.take() {
            current.stop.store(true, Ordering::Relaxed);
            let _ = app.emit(
                "youknowasr://history-playback",
                PlaybackPayload::stopped(current.id),
            );
        }
    }
    history::clear_history()
}

#[tauri::command]
fn delete_history_entry(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    id: u64,
) -> Result<(), String> {
    if let Ok(mut guard) = state.history_playback.lock() {
        if guard.as_ref().map(|p| p.id) == Some(id) {
            if let Some(current) = guard.take() {
                current.stop.store(true, Ordering::Relaxed);
                let _ = app.emit(
                    "youknowasr://history-playback",
                    PlaybackPayload::stopped(current.id),
                );
            }
        }
    }
    history::delete_entry(id)
}

#[tauri::command]
fn get_history_audio(id: u64) -> Result<tauri::ipc::Response, String> {
    history::read_audio(id).map(tauri::ipc::Response::new)
}

#[tauri::command]
fn play_history_audio(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    id: u64,
    start_ms: Option<u64>,
) -> Result<(), String> {
    let mut guard = state
        .history_playback
        .lock()
        .map_err(|_| "playback lock poisoned".to_string())?;
    if let Some(current) = guard.as_ref() {
        if current.id == id && !current.control.is_done() {
            if let Some(ms) = start_ms {
                current.control.seek_ms(ms);
            }
            current.control.set_paused(false);
            let position_ms = current.control.position_ms();
            let duration_ms = current.control.duration_ms();
            drop(guard);
            let _ = app.emit(
                "youknowasr://history-playback",
                PlaybackPayload::playing(id, position_ms, duration_ms),
            );
            return Ok(());
        }
    }
    if let Some(previous) = guard.take() {
        previous.stop.store(true, Ordering::Relaxed);
    }
    drop(guard);
    let samples = history::read_audio_samples(id)?;
    if samples.is_empty() {
        return Err("recording is empty".into());
    }
    let stop = Arc::new(AtomicBool::new(false));
    let duration_ms = ((samples.len() as u64).saturating_mul(1000)) / 16_000;
    let start = start_ms.unwrap_or(0).min(duration_ms.saturating_sub(1));
    let control = crate::audio::PlaybackControl::new(samples.len(), start);
    let output_device = state
        .settings
        .lock()
        .ok()
        .and_then(|s| s.selected_output_device.clone());
    if let Ok(mut guard) = state.history_playback.lock() {
        *guard = Some(HistoryPlayback {
            id,
            stop: Arc::clone(&stop),
            control: control.clone(),
        });
    }
    let _ = app.emit(
        "youknowasr://history-playback",
        PlaybackPayload::playing(id, control.position_ms(), control.duration_ms()),
    );
    let app_done = app.clone();
    let state_done = Arc::clone(&state);
    let app_progress = app.clone();
    let mut last_progress = u64::MAX;
    let res = crate::audio::play_mono_16k(
        samples,
        output_device,
        stop,
        control,
        Box::new(move |position_ms, duration_ms| {
            if position_ms == last_progress {
                return;
            }
            last_progress = position_ms;
            let _ = app_progress.emit(
                "youknowasr://history-playback",
                PlaybackPayload::playing(id, position_ms, duration_ms),
            );
        }),
        Box::new(move || {
            if let Ok(mut guard) = state_done.history_playback.lock() {
                if guard.as_ref().map(|p| p.id) == Some(id) {
                    *guard = None;
                }
            }
            let _ = app_done.emit(
                "youknowasr://history-playback",
                PlaybackPayload::stopped(id),
            );
        }),
    );
    if let Err(err) = res {
        if let Ok(mut guard) = state.history_playback.lock() {
            if guard.as_ref().map(|p| p.id) == Some(id) {
                *guard = None;
            }
        }
        let _ = app.emit(
            "youknowasr://history-playback",
            PlaybackPayload::stopped(id),
        );
        return Err(err);
    }
    Ok(())
}

#[tauri::command]
fn pause_history_audio(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    id: u64,
) -> Result<(), String> {
    let guard = state
        .history_playback
        .lock()
        .map_err(|_| "playback lock poisoned".to_string())?;
    if let Some(current) = guard.as_ref() {
        if current.id == id && !current.control.is_done() {
            current.control.set_paused(true);
            let position_ms = current.control.position_ms();
            let duration_ms = current.control.duration_ms();
            drop(guard);
            let _ = app.emit(
                "youknowasr://history-playback",
                PlaybackPayload::paused(id, position_ms, duration_ms),
            );
        }
    }
    Ok(())
}

#[tauri::command]
fn seek_history_audio(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    id: u64,
    position_ms: u64,
) -> Result<(), String> {
    let guard = state
        .history_playback
        .lock()
        .map_err(|_| "playback lock poisoned".to_string())?;
    if let Some(current) = guard.as_ref() {
        if current.id == id {
            current.control.seek_ms(position_ms);
            let paused = current.control.is_paused();
            let position_ms = current.control.position_ms();
            let duration_ms = current.control.duration_ms();
            drop(guard);
            let payload = if paused {
                PlaybackPayload::paused(id, position_ms, duration_ms)
            } else {
                PlaybackPayload::playing(id, position_ms, duration_ms)
            };
            let _ = app.emit("youknowasr://history-playback", payload);
        }
    }
    Ok(())
}

#[tauri::command]
fn stop_history_audio(app: AppHandle, state: State<'_, Arc<AppState>>) -> Result<(), String> {
    if let Ok(mut guard) = state.history_playback.lock() {
        if let Some(current) = guard.take() {
            current.stop.store(true, Ordering::Relaxed);
            let _ = app.emit(
                "youknowasr://history-playback",
                PlaybackPayload::stopped(current.id),
            );
        }
    }
    Ok(())
}

#[tauri::command]
fn copy_text(text: String) -> Result<(), String> {
    paste::write_clipboard(&text)
}

fn emit_update_state(app: &AppHandle, state: &AppState) {
    let snapshot = state
        .update_state
        .lock()
        .map(|s| s.clone())
        .unwrap_or_default();
    let _ = app.emit("youknowasr://update-state", snapshot);
}

fn start_update_download(app: AppHandle, state: Arc<AppState>, info: update::UpdateInfo) {
    if let Ok(us) = state.update_state.lock() {
        if us.ready && us.info.as_ref().map(|i| i.version.clone()) == Some(info.version.clone()) {
            return;
        }
    }
    if state.update_downloading.swap(true, Ordering::SeqCst) {
        return;
    }
    thread::spawn(move || {
        let (Some(url), Some(filename)) = (info.asset_url.clone(), info.asset_name.clone()) else {
            if let Ok(mut us) = state.update_state.lock() {
                us.downloading = false;
                us.error = Some("This release has no Windows installer attached.".into());
            }
            state.update_downloading.store(false, Ordering::SeqCst);
            emit_update_state(&app, &state);
            return;
        };
        if let Ok(mut us) = state.update_state.lock() {
            us.downloading = true;
            us.ready = false;
            us.path = None;
            us.error = None;
            us.progress = Some(UpdateProgressView {
                downloaded: 0,
                total: info.asset_size,
            });
        }
        emit_update_state(&app, &state);
        let dest_dir = std::env::temp_dir().join("youknowasr-update");
        let app_p = app.clone();
        let state_p = Arc::clone(&state);
        let mut last_emit = std::time::Instant::now();
        let res = update::download_update(&url, &dest_dir, &filename, move |downloaded, total| {
            if let Ok(mut us) = state_p.update_state.lock() {
                us.progress = Some(UpdateProgressView { downloaded, total });
            }
            if last_emit.elapsed() >= Duration::from_millis(120) {
                last_emit = std::time::Instant::now();
                emit_update_state(&app_p, &state_p);
            }
        });
        match res {
            Ok(path) => {
                if let Ok(mut us) = state.update_state.lock() {
                    us.downloading = false;
                    us.ready = true;
                    us.path = Some(path.to_string_lossy().into_owned());
                    us.error = None;
                }
            }
            Err(err) => {
                if let Ok(mut us) = state.update_state.lock() {
                    us.downloading = false;
                    us.ready = false;
                    us.error = Some(err);
                }
            }
        }
        state.update_downloading.store(false, Ordering::SeqCst);
        emit_update_state(&app, &state);
    });
}

fn check_update_inner(
    app: &AppHandle,
    state: &Arc<AppState>,
    channel: &str,
    auto_download: bool,
) -> Result<Option<update::UpdateInfo>, String> {
    if state.update_checking.swap(true, Ordering::SeqCst) {
        return Ok(state
            .update_state
            .lock()
            .ok()
            .and_then(|s| s.info.clone()));
    }
    if let Ok(mut us) = state.update_state.lock() {
        us.checking = true;
        us.error = None;
        us.channel = channel.to_string();
    }
    emit_update_state(app, state);
    let result = update::check_for_update(channel, env!("CARGO_PKG_VERSION"));
    state.update_checking.store(false, Ordering::SeqCst);
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    match &result {
        Ok(Some(info)) => {
            if let Ok(mut us) = state.update_state.lock() {
                us.checking = false;
                us.info = Some(info.clone());
                us.last_checked_ms = Some(now_ms);
                us.error = None;
            }
            emit_update_state(app, state);
            if auto_download {
                start_update_download(app.clone(), Arc::clone(state), info.clone());
            }
        }
        Ok(None) => {
            if let Ok(mut us) = state.update_state.lock() {
                us.checking = false;
                us.info = None;
                us.ready = false;
                us.path = None;
                us.progress = None;
                us.downloading = false;
                us.last_checked_ms = Some(now_ms);
                us.error = None;
            }
            emit_update_state(app, state);
        }
        Err(err) => {
            if let Ok(mut us) = state.update_state.lock() {
                us.checking = false;
                us.error = Some(err.clone());
                us.last_checked_ms = Some(now_ms);
            }
            emit_update_state(app, state);
        }
    }
    result
}

fn spawn_update_checker(app: AppHandle, state: Arc<AppState>) {
    let _ = thread::Builder::new()
        .name("youknowasr-updater".into())
        .spawn(move || {
            thread::sleep(Duration::from_secs(60));
            loop {
                let (auto, channel) = state
                    .settings
                    .lock()
                    .map(|s| (s.auto_update_check, s.update_channel.clone()))
                    .unwrap_or((true, "stable".into()));
                if auto {
                    let _ = check_update_inner(&app, &state, &channel, true);
                }
                thread::sleep(Duration::from_secs(24 * 60 * 60));
            }
        });
}

#[cfg(target_os = "windows")]
fn launch_update_installer(path: &str) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| format!("current exe: {e}"))?;
    let exe_s = exe.to_string_lossy().replace('\'', "''");
    let path_s = path.replace('\'', "''");
    let script = if path.to_ascii_lowercase().ends_with(".msi") {
        format!(
            "Start-Process -Wait -FilePath 'msiexec.exe' -ArgumentList '/i','{path_s}','/qn','/norestart'; Start-Process -FilePath '{exe_s}'"
        )
    } else {
        format!(
            "Start-Process -Wait -FilePath '{path_s}' -ArgumentList '/S'; Start-Process -FilePath '{exe_s}'"
        )
    };
    std::process::Command::new("powershell")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
        .spawn()
        .map_err(|e| format!("launch updater: {e}"))?;
    Ok(())
}

#[cfg(not(target_os = "windows"))]
fn launch_update_installer(path: &str) -> Result<(), String> {
    std::process::Command::new("xdg-open")
        .arg(path)
        .spawn()
        .map_err(|e| format!("launch updater: {e}"))?;
    Ok(())
}

#[tauri::command]
fn get_update_state(state: State<'_, Arc<AppState>>) -> UpdateState {
    state
        .update_state
        .lock()
        .map(|s| s.clone())
        .unwrap_or_default()
}

#[tauri::command]
async fn check_for_update(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    channel: String,
) -> Result<Option<update::UpdateInfo>, String> {
    let app = app.clone();
    let st = Arc::clone(&state);
    tauri::async_runtime::spawn_blocking(move || check_update_inner(&app, &st, &channel, true))
        .await
        .map_err(|e| format!("update check task: {e}"))?
}

#[tauri::command]
fn install_update(app: AppHandle, state: State<'_, Arc<AppState>>) -> Result<(), String> {
    let path = state
        .update_state
        .lock()
        .map_err(|_| "update lock poisoned".to_string())?
        .path
        .clone();
    let Some(path) = path else {
        return Err("No update is ready to install yet.".into());
    };
    if !Path::new(&path).is_file() {
        return Err("update installer not found".into());
    }
    if let Ok(mut guard) = state.history_playback.lock() {
        if let Some(current) = guard.take() {
            current.stop.store(true, Ordering::Relaxed);
        }
    }
    let _ = state.worker.unload_now();
    launch_update_installer(&path)?;
    app.exit(0);
    Ok(())
}

#[tauri::command]
fn list_compute_devices() -> Vec<String> {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::Graphics::Dxgi::{
            CreateDXGIFactory1, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE,
        };
        let mut names = Vec::new();
        unsafe {
            if let Ok(factory) = CreateDXGIFactory1::<IDXGIFactory1>() {
                let mut index = 0u32;
                while let Ok(adapter) = factory.EnumAdapters1(index) {
                    if let Ok(desc) = adapter.GetDesc1() {
                        if (desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32) == 0 {
                            let end = desc
                                .Description
                                .iter()
                                .position(|&c| c == 0)
                                .unwrap_or(desc.Description.len());
                            let name =
                                String::from_utf16_lossy(&desc.Description[..end]).trim().to_string();
                            if !name.is_empty() && !names.contains(&name) {
                                names.push(name);
                            }
                        }
                    }
                    index += 1;
                    if index > 16 {
                        break;
                    }
                }
            }
        }
        names
    }
    #[cfg(not(target_os = "windows"))]
    {
        Vec::new()
    }
}

#[tauri::command]
fn download_update(app: AppHandle, url: String, filename: String) -> Result<(), String> {
    thread::spawn(move || {
        let dest_dir = std::env::temp_dir().join("youknowasr-update");
        let app_prog = app.clone();
        let res = update::download_update(&url, &dest_dir, &filename, move |downloaded, total| {
            let _ = app_prog.emit(
                "youknowasr://update-progress",
                UpdateProgressPayload {
                    downloaded,
                    total,
                    done: false,
                    error: None,
                    path: None,
                },
            );
        });
        let (error, path) = match res {
            Ok(path) => (None, Some(path.to_string_lossy().into_owned())),
            Err(err) => (Some(err), None),
        };
        let _ = app.emit(
            "youknowasr://update-progress",
            UpdateProgressPayload {
                downloaded: 0,
                total: 0,
                done: true,
                error,
                path,
            },
        );
    });
    Ok(())
}

#[tauri::command]
fn run_update_installer(app: AppHandle, path: String) -> Result<(), String> {
    if !Path::new(&path).is_file() {
        return Err("update installer not found".into());
    }
    app.opener()
        .open_path(path, None::<&str>)
        .map_err(|e| format!("run installer: {e}"))
}

#[tauri::command]
fn probe_paste_tools() -> PasteToolReport {
    paste::probe_paste_tools()
}

#[tauri::command]
fn open_models_dir() -> Result<(), String> {
    let dir = settings::models_dir();
    let _ = std::fs::create_dir_all(&dir);
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("explorer").arg(&dir).spawn();
    #[cfg(not(target_os = "windows"))]
    let _ = std::process::Command::new("xdg-open").arg(&dir).spawn();
    Ok(())
}

pub fn hud_selftest(out_dir: &str) -> Result<String, String> {
    native_hud::selftest(out_dir)
}

pub fn run() {
    let state = match AppState::new() {
        Ok(s) => Arc::new(s),
        Err(err) => {
            eprintln!("Failed to initialize YouKnowASR: {err}");
            std::process::exit(1);
        }
    };

    let state_for_setup = Arc::clone(&state);

    tauri::Builder::default()
        .manage(state)
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if args.iter().any(|a| a == "--toggle-dictation") {
                toggle_dictation(app);
            } else if args.iter().any(|a| a == "--cancel-dictation") {
                let st = app.state::<Arc<AppState>>();
                let _ = cancel_dictation_inner(app, &st);
            } else {
                show_main_window(app);
            }
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec![]),
        ))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .setup(move |app| {
            let handle = app.handle().clone();
            sound::prewarm();

            native_hud::init(handle.clone());
            if let Ok(threads) = state_for_setup
                .settings
                .lock()
                .map(|s| s.threads)
            {
                recognition::set_decode_threads(threads);
            }
            // Non-Windows keeps the WebView overlay; create its window here so
            // Windows never instantiates a status WebView.
            #[cfg(not(target_os = "windows"))]
            {
                if handle.get_webview_window("status_pill").is_none() {
                    let _ = tauri::WebviewWindowBuilder::new(
                        &handle,
                        "status_pill",
                        tauri::WebviewUrl::App("status-pill.html".into()),
                    )
                    .title("YouKnowASR Status")
                    .inner_size(230.0, 54.0)
                    .decorations(false)
                    .transparent(true)
                    .always_on_top(true)
                    .skip_taskbar(true)
                    .focusable(false)
                    .visible(false)
                    .resizable(false)
                    .shadow(false)
                    .build();
                }
                if let Some(pill_win) = handle.get_webview_window("status_pill") {
                    overlay_window::init_overlay(&pill_win);
                    eprintln!(
                        "YouKnowASR overlay layer-shell active: {}",
                        overlay_window::is_layer_shell_active()
                    );
                }
            }

            let open_item =
                MenuItem::with_id(&handle, "open", "Open YouKnowASR", true, None::<&str>)?;
            let toggle_item = MenuItem::with_id(
                &handle,
                "toggle",
                "Start / Stop Dictation",
                true,
                None::<&str>,
            )?;
            let cancel_item =
                MenuItem::with_id(&handle, "cancel", "Cancel Dictation", true, None::<&str>)?;
            let quit_item =
                MenuItem::with_id(&handle, "quit", "Quit YouKnowASR", true, None::<&str>)?;
            let menu = Menu::with_items(
                &handle,
                &[&open_item, &toggle_item, &cancel_item, &quit_item],
            )?;

            let init_bytes = if state_for_setup.snapshot().required_installed {
                ICON_IDLE
            } else {
                ICON_WARN
            };
            let tray_img = Image::from_bytes(init_bytes)?;
            let tray = TrayIconBuilder::with_id(TRAY_ID)
                .icon(tray_img)
                .tooltip("YouKnowASR — Offline Voice Dictation")
                .menu(&menu)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" => show_main_window(app),
                    "toggle" => toggle_dictation(app),
                    "cancel" => {
                        let st = app.state::<Arc<AppState>>();
                        let _ = cancel_dictation_inner(app, &st);
                    }
                    "quit" => {
                        let st = app.state::<Arc<AppState>>();
                        system_audio::restore_system_audio();
                        let _ = st.worker.unload_now();
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_main_window(tray.app_handle());
                    }
                })
                .build(&handle)?;
            let show_tray = state_for_setup
                .settings
                .lock()
                .map(|s| s.show_tray_icon)
                .unwrap_or(true);
            let _ = tray.set_visible(show_tray);

            shortcut::init(handle.clone());
            let (shortcut, keyboard_impl) = state_for_setup
                .settings
                .lock()
                .map(|s| (s.shortcut.clone(), s.keyboard_implementation.clone()))
                .unwrap_or_else(|_| (String::new(), "tauri".into()));
            match register_shortcut(&handle, &shortcut, &keyboard_impl) {
                Ok(()) => {
                    record_shortcut_state(&state_for_setup, !shortcut.trim().is_empty(), None)
                }
                Err(err) => {
                    eprintln!("YouKnowASR shortcut unavailable: {err}");
                    record_shortcut_state(&state_for_setup, false, Some(err.clone()));
                    let _ = handle.emit("youknowasr://notice", err);
                }
            }

            spawn_event_forwarder(handle.clone(), Arc::clone(&state_for_setup));
            spawn_update_checker(handle.clone(), Arc::clone(&state_for_setup));
            auto_provision_required(handle.clone(), Arc::clone(&state_for_setup));
            // Silently restore Wayland RemoteDesktop auto-paste session if user previously approved it.
            if wayland_paste::has_saved_token() {
                thread::spawn(|| {
                    let _ = wayland_paste::connect_portal();
                });
            }
            if std::env::args().any(|a| a == "--toggle-dictation") {
                let app_toggle = handle.clone();
                thread::spawn(move || {
                    thread::sleep(Duration::from_millis(250));
                    toggle_dictation(&app_toggle);
                });
            }
            let show_tray_icon = state_for_setup
                .settings
                .lock()
                .map(|s| s.show_tray_icon)
                .unwrap_or(true);
            let start_hidden = (std::env::args().any(|a| a == "--minimized")
                || state_for_setup
                    .settings
                    .lock()
                    .map(|s| s.start_hidden)
                    .unwrap_or(false))
                && show_tray_icon;
            if let Some(win) = handle.get_webview_window("main") {
                if start_hidden {
                    let _ = win.hide();
                } else {
                    show_main_window(&handle);
                }
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let app = window.app_handle();
                let (close_to_tray, show_tray) = app
                    .state::<Arc<AppState>>()
                    .settings
                    .lock()
                    .map(|s| (s.close_to_tray, s.show_tray_icon))
                    .unwrap_or((true, true));
                if close_to_tray && show_tray {
                    let _ = window.hide();
                    api.prevent_close();
                } else {
                    system_audio::restore_system_audio();
                    let state = app.state::<Arc<AppState>>();
                    let _ = state.worker.unload_now();
                    app.exit(0);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_status,
            get_settings,
            update_settings,
            list_devices,
            list_output_devices,
            start_dictation,
            stop_dictation,
            cancel_dictation,
            unload_worker,
            list_catalog,
            download_asset,
            cancel_download,
            delete_asset,
            import_local_file,
            transcribe_file,
            cancel_file_job,
            list_history,
            clear_history,
            delete_history_entry,
            get_history_audio,
            play_history_audio,
            pause_history_audio,
            seek_history_audio,
            stop_history_audio,
            copy_text,
            probe_paste_tools,
            open_models_dir,
            set_shortcut_paused,
            install_wayland_toggle_entry,
            enable_wayland_autopaste,
            get_overlay_config,
            resize_overlay,
            move_overlay,
            move_overlay_by,
            set_overlay_input_region,
            save_overlay_position,
            preview_overlay,
            get_update_state,
            check_for_update,
            install_update,
            download_update,
            run_update_installer,
            list_compute_devices,
        ])
        .run(tauri::generate_context!())
        .expect("error running YouKnowASR desktop application");
}
