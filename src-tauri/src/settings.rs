use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

pub const APP_ID: &str = "com.youknowmako.youknowasr";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SoundTheme {
    #[default]
    Builtin,
    HandyMarimba,
    HandyPop,
    HexClick,
    HexSignature,
    HexClassic,
    HexSoft,
    HexWood,
    HexAnalog,
    HexThock,
    HexRiseAndFall,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VocabularyEntry {
    pub term: String,
    #[serde(default)]
    pub sounds_like: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PasteMethod {
    ShiftInsert,
    CtrlV,
    CtrlShiftV,
    #[serde(alias = "copy_only")]
    None,
}

impl Default for PasteMethod {
    fn default() -> Self {
        #[cfg(target_os = "linux")]
        {
            Self::ShiftInsert
        }
        #[cfg(not(target_os = "linux"))]
        {
            Self::CtrlV
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClipboardHandling {
    #[default]
    DontModify,
    CopyToClipboard,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AutoSubmitKey {
    #[default]
    Enter,
    CtrlEnter,
    SuperEnter,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OverlayStyle {
    None,
    HandyPill,
    #[serde(alias = "hex_classic")]
    HexHud,
}

impl Default for OverlayStyle {
    fn default() -> Self {
        Self::HexHud
    }
}

impl OverlayStyle {
    pub fn is_hex_fixed(self) -> bool {
        matches!(self, Self::HexHud)
    }

    pub fn is_kept(self) -> bool {
        matches!(self, Self::None | Self::HandyPill | Self::HexHud)
    }

    pub fn dimensions(self) -> (f64, f64) {
        match self {
            Self::None => (1.0, 1.0),
            Self::HandyPill => (392.0, 156.0),
            Self::HexHud => (136.0, 56.0),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    pub active_pack_id: Option<String>,
    pub language: String,
    pub auto_language: bool,
    pub min_lid_confidence: f32,
    pub history_enabled: bool,
    #[serde(default = "default_history_limit")]
    pub history_limit: usize,
    #[serde(default = "default_recording_retention")]
    pub recording_retention_period: String,
    pub paste_method: PasteMethod,
    #[serde(default)]
    pub clipboard_handling: ClipboardHandling,
    #[serde(default)]
    pub auto_submit: bool,
    #[serde(default)]
    pub auto_submit_key: AutoSubmitKey,
    #[serde(default)]
    pub append_trailing_space: bool,
    pub sound_effects: bool,
    pub sound_theme: SoundTheme,
    #[serde(default = "default_audio_feedback_volume")]
    pub audio_feedback_volume: f32,
    #[serde(default)]
    pub selected_output_device: Option<String>,
    #[serde(default)]
    pub mute_while_recording: bool,
    pub update_channel: String,
    pub auto_update_check: bool,
    pub keep_recordings: bool,
    #[serde(default = "default_shortcut_mode")]
    pub shortcut_mode: String,
    #[serde(default = "default_hold_threshold_ms")]
    pub hold_threshold_ms: u64,
    #[serde(default = "default_cancel_shortcut")]
    pub cancel_shortcut: String,
    #[serde(default = "default_keyboard_implementation")]
    pub keyboard_implementation: String,
    #[serde(default)]
    pub low_cpu: bool,
    #[serde(default = "default_compute_device")]
    pub compute_device: String,
    pub vocabulary: Vec<VocabularyEntry>,
    #[serde(default = "default_true")]
    pub show_overlay_text: bool,
    #[serde(default = "default_overlay_position")]
    pub overlay_position: String,
    pub mixed_languages: bool,
    pub secondary_pack_id: Option<String>,
    pub secondary_language: Option<String>,
    pub overlay_style: OverlayStyle,
    pub overlay_x: Option<i32>,
    pub overlay_y: Option<i32>,
    #[serde(default = "default_idle_unload_secs")]
    pub idle_unload_secs: u64,
    #[serde(default = "default_model_unload_timeout")]
    pub model_unload_timeout: String,
    pub threads: usize,
    #[serde(default = "default_shortcut")]
    pub shortcut: String,
    pub autostart: bool,
    #[serde(default = "default_true")]
    pub close_to_tray: bool,
    #[serde(default)]
    pub start_hidden: bool,
    #[serde(default = "default_true")]
    pub show_tray_icon: bool,
    pub input_device: Option<String>,
    #[serde(default = "default_app_language")]
    pub app_language: String,
    #[serde(default = "default_true")]
    pub filler_word_removal_enabled: bool,
    #[serde(default)]
    pub custom_filler_words: Option<Vec<String>>,
}

fn default_true() -> bool {
    true
}
fn default_history_limit() -> usize {
    500
}
fn default_recording_retention() -> String {
    "preserve_limit".into()
}
fn default_shortcut_mode() -> String {
    "auto".into()
}
fn default_hold_threshold_ms() -> u64 {
    300
}
fn default_cancel_shortcut() -> String {
    "Escape".into()
}
fn default_keyboard_implementation() -> String {
    "tauri".into()
}
pub fn default_compute_device() -> String {
    "cpu".into()
}
fn default_overlay_position() -> String {
    "bottom".into()
}
fn default_idle_unload_secs() -> u64 {
    60
}
fn default_model_unload_timeout() -> String {
    "min1".into()
}
fn default_shortcut() -> String {
    "Ctrl+Space".into()
}
fn default_audio_feedback_volume() -> f32 {
    1.0
}
fn default_app_language() -> String {
    "en".into()
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            active_pack_id: None,
            language: "en".into(),
            auto_language: false,
            min_lid_confidence: 0.60,
            history_enabled: false,
            history_limit: default_history_limit(),
            recording_retention_period: default_recording_retention(),
            paste_method: PasteMethod::default(),
            clipboard_handling: ClipboardHandling::DontModify,
            auto_submit: false,
            auto_submit_key: AutoSubmitKey::Enter,
            append_trailing_space: false,
            sound_effects: true,
            sound_theme: SoundTheme::Builtin,
            audio_feedback_volume: default_audio_feedback_volume(),
            selected_output_device: None,
            mute_while_recording: false,
            update_channel: "stable".into(),
            auto_update_check: true,
            keep_recordings: true,
            shortcut_mode: default_shortcut_mode(),
            hold_threshold_ms: default_hold_threshold_ms(),
            cancel_shortcut: default_cancel_shortcut(),
            keyboard_implementation: default_keyboard_implementation(),
            low_cpu: false,
            compute_device: default_compute_device(),
            vocabulary: Vec::new(),
            show_overlay_text: true,
            overlay_position: default_overlay_position(),
            mixed_languages: false,
            secondary_pack_id: None,
            secondary_language: None,
            overlay_style: OverlayStyle::HexHud,
            overlay_x: None,
            overlay_y: None,
            idle_unload_secs: default_idle_unload_secs(),
            model_unload_timeout: default_model_unload_timeout(),
            threads: 4,
            shortcut: default_shortcut(),
            autostart: false,
            close_to_tray: true,
            start_hidden: false,
            show_tray_icon: true,
            input_device: None,
            app_language: default_app_language(),
            filler_word_removal_enabled: true,
            custom_filler_words: None,
        }
    }
}

pub fn config_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(APP_ID)
}

pub fn data_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(APP_ID)
}

pub fn models_dir() -> PathBuf {
    data_dir().join("models")
}

pub fn settings_path() -> PathBuf {
    config_dir().join("settings.json")
}

pub fn load_settings() -> AppSettings {
    let path = settings_path();
    let Ok(raw) = fs::read_to_string(&path) else {
        return AppSettings::default();
    };
    let legacy: serde_json::Value = serde_json::from_str(&raw).unwrap_or_default();
    let mut settings: AppSettings = serde_json::from_str(&raw).unwrap_or_default();
    if settings.recording_retention_period == "preserve_limit"
        && legacy.get("recordingRetentionPeriod").is_none()
    {
        if let Some(old) = legacy.get("historyRetention").and_then(|v| v.as_str()) {
            settings.recording_retention_period = match old {
                "day" => "days3",
                "week" => "weeks2",
                "month" => "months3",
                "forever" => "never",
                _ => "preserve_limit",
            }
            .into();
        }
    }
    if legacy.get("clipboardHandling").is_none() {
        if legacy.get("restoreClipboard").and_then(|v| v.as_bool()) == Some(false) {
            settings.clipboard_handling = ClipboardHandling::CopyToClipboard;
        }
    }
    if legacy.get("startHidden").is_none()
        && legacy.get("startMinimized").and_then(|v| v.as_bool()) == Some(true)
    {
        settings.start_hidden = true;
    }
    if legacy.get("modelUnloadTimeout").is_none() {
        settings.model_unload_timeout = match settings.idle_unload_secs {
            0 => "never",
            1..=60 => "min1",
            61..=120 => "min2",
            121..=300 => "min5",
            301..=600 => "min10",
            601..=900 => "min15",
            _ => "hour1",
        }
        .into();
    }
    settings.threads = settings.threads.clamp(1, 16);
    settings.min_lid_confidence = settings.min_lid_confidence.clamp(0.1, 0.99);
    settings.history_limit = settings.history_limit.clamp(1, 10_000);
    settings.audio_feedback_volume = settings.audio_feedback_volume.clamp(0.0, 1.0);
    settings.hold_threshold_ms = settings.hold_threshold_ms.clamp(50, 2000);
    settings.idle_unload_secs = settings.idle_unload_secs.clamp(1, 86_400);
    if !settings.overlay_style.is_kept() {
        settings.overlay_style = OverlayStyle::HexHud;
    }
    if settings.shortcut == "Super+O" {
        settings.shortcut = "Ctrl+Space".into();
    }
    if !matches!(
        settings.recording_retention_period.as_str(),
        "never" | "preserve_limit" | "days3" | "weeks2" | "months3"
    ) {
        settings.recording_retention_period = default_recording_retention();
    }
    if !matches!(settings.shortcut_mode.as_str(), "auto" | "hold" | "toggle") {
        settings.shortcut_mode = default_shortcut_mode();
    }
    if !matches!(settings.overlay_position.as_str(), "bottom" | "top") {
        settings.overlay_position = default_overlay_position();
    }
    if !matches!(
        settings.keyboard_implementation.as_str(),
        "tauri" | "handy_keys"
    ) {
        settings.keyboard_implementation = default_keyboard_implementation();
    }
    if !matches!(
        settings.model_unload_timeout.as_str(),
        "never" | "immediately" | "min1" | "min2" | "min5" | "min10" | "min15" | "hour1"
    ) {
        settings.model_unload_timeout = default_model_unload_timeout();
    }
    if settings.compute_device.trim().is_empty() {
        settings.compute_device = default_compute_device();
    }
    if settings.app_language.trim().is_empty() {
        settings.app_language = default_app_language();
    }
    settings.idle_unload_secs = model_unload_duration(&settings.model_unload_timeout)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    settings
}

pub fn model_unload_duration(value: &str) -> Option<std::time::Duration> {
    use std::time::Duration;
    match value {
        "never" => None,
        "immediately" => Some(Duration::ZERO),
        "min1" => Some(Duration::from_secs(60)),
        "min2" => Some(Duration::from_secs(120)),
        "min5" => Some(Duration::from_secs(300)),
        "min10" => Some(Duration::from_secs(600)),
        "min15" => Some(Duration::from_secs(900)),
        "hour1" => Some(Duration::from_secs(3600)),
        _ => Some(Duration::from_secs(60)),
    }
}

pub fn save_settings(settings: &AppSettings) -> Result<(), String> {
    write_json_atomic(&settings_path(), settings)
}

pub fn write_json_atomic<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create dir {}: {e}", parent.display()))?;
    }
    let stamp = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp = path.with_extension(format!("json.tmp.{}.{stamp}", std::process::id()));
    let data = serde_json::to_vec_pretty(value).map_err(|e| format!("serialize json: {e}"))?;
    {
        let mut file = File::create(&tmp).map_err(|e| format!("create temp file: {e}"))?;
        file.write_all(&data)
            .map_err(|e| format!("write temp file: {e}"))?;
        file.sync_all()
            .map_err(|e| format!("sync temp file: {e}"))?;
    }
    fs::rename(&tmp, path).map_err(|e| format!("rename {}: {e}", path.display()))
}
