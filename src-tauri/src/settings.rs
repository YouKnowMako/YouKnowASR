use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

pub const APP_ID: &str = "com.youknowmako.youknowasr";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SoundTheme {
    /// Original YouKnowASR synthesized chimes.
    #[default]
    Builtin,
    /// Handy's marimba start/stop cues.
    HandyMarimba,
    /// Handy's pop start/stop cues.
    HandyPop,
    /// Hex's click start/stop/cancel cues.
    HexClick,
    /// Hex's signature kalimba motif.
    HexSignature,
    /// Hex's original classic tones.
    HexClassic,
    /// Hex's soft start with the rise-and-fall stop.
    HexSoft,
    /// Hex's wooden cues.
    HexWood,
    /// Hex's analog synth cues.
    HexAnalog,
    /// Hex's thock cues.
    HexThock,
    /// Hex's rising start with a lower stop.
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
    #[cfg(target_os = "macos")]
    DirectType,
    ShiftInsert,
    CtrlV,
    CtrlShiftV,
    CopyOnly,
}

impl Default for PasteMethod {
    fn default() -> Self {
        #[cfg(target_os = "macos")]
        {
            Self::DirectType
        }
        #[cfg(target_os = "linux")]
        {
            Self::ShiftInsert
        }
        #[cfg(all(not(target_os = "macos"), not(target_os = "linux")))]
        {
            Self::CtrlV
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OverlayStyle {
    None,
    #[serde(alias = "pill")]
    MonoTitaniumPill,
    FrostedGlassPill,
    LiveBarsCapsule,
    PorcelainLight,
    TitaniumOrb,
    RadarRipple,
    MicroCornerChip,
    ProgressRingDial,
    DynamicIsland,
    IslandLiveText,
    TopEdgeRibbon,
    FloatingDockBar,
    HandyPill,
    HexHud,
    HexClassic,
    LiveSubtitleCard,
    GlassSpeechBubble,
    SplitActionCard,
    TerminalBox,
    BraunHardware,
    AuroraGlowBar,
    VerticalSideRail,
    DualToneSplitPill,
}

impl Default for OverlayStyle {
    fn default() -> Self {
        Self::HexHud
    }
}

impl OverlayStyle {
    pub fn is_top_edge(self) -> bool {
        self == Self::TopEdgeRibbon
    }

    /// Hex's HUD styles sit fixed like Hex's own overlay: never dragged, and
    /// anchored to the edge of the work area with Hex's gap.
    pub fn is_hex_fixed(self) -> bool {
        matches!(self, Self::HexHud | Self::HexClassic)
    }

    /// The overlay styles kept in the picker. Older saved styles migrate to
    /// Hex Dot Scope, the default.
    pub fn is_kept(self) -> bool {
        matches!(
            self,
            Self::None
                | Self::HandyPill
                | Self::HexHud
                | Self::HexClassic
                | Self::FrostedGlassPill
                | Self::TitaniumOrb
        )
    }

    pub fn dimensions(self) -> (f64, f64) {
        match self {
            Self::None => (1.0, 1.0),
            Self::MonoTitaniumPill | Self::PorcelainLight | Self::DualToneSplitPill => (268.0, 96.0),
            Self::FrostedGlassPill | Self::DynamicIsland => (272.0, 96.0),
            Self::LiveBarsCapsule => (272.0, 98.0),
            Self::TitaniumOrb => (140.0, 140.0),
            Self::RadarRipple => (136.0, 156.0),
            Self::MicroCornerChip => (196.0, 84.0),
            Self::ProgressRingDial => (128.0, 128.0),
            Self::IslandLiveText => (400.0, 108.0),
            Self::TopEdgeRibbon => (430.0, 96.0),
            Self::FloatingDockBar => (332.0, 98.0),
            Self::HandyPill => (392.0, 156.0),
            Self::HexHud => (136.0, 56.0),
            Self::HexClassic => (136.0, 56.0),
            Self::LiveSubtitleCard => (400.0, 136.0),
            Self::GlassSpeechBubble => (388.0, 156.0),
            Self::SplitActionCard => (396.0, 140.0),
            Self::TerminalBox => (396.0, 124.0),
            Self::BraunHardware => (268.0, 98.0),
            Self::AuroraGlowBar => (308.0, 102.0),
            Self::VerticalSideRail => (108.0, 228.0),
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
    pub paste_method: PasteMethod,
    pub restore_clipboard: bool,
    pub sound_effects: bool,
    pub sound_theme: SoundTheme,
    pub update_channel: String,
    pub auto_update_check: bool,
    pub keep_recordings: bool,
    #[serde(default = "default_history_retention")]
    pub history_retention: String,
    #[serde(default = "default_shortcut_mode")]
    pub shortcut_mode: String,
    #[serde(default)]
    pub low_cpu: bool,
    #[serde(default = "default_compute_device")]
    pub compute_device: String,
    pub vocabulary: Vec<VocabularyEntry>,
    pub live_typing: bool,
    pub show_overlay_text: bool,
    pub mixed_languages: bool,
    pub secondary_pack_id: Option<String>,
    pub secondary_language: Option<String>,
    pub overlay_style: OverlayStyle,
    pub overlay_x: Option<i32>,
    pub overlay_y: Option<i32>,
    pub idle_unload_secs: u64,
    pub threads: usize,
    pub shortcut: String,
    pub autostart: bool,
    #[serde(default)]
    pub start_minimized: bool,
    pub input_device: Option<String>,
    #[cfg(target_os = "macos")]
    pub onboarding_completed: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            active_pack_id: None,
            language: "en".into(),
            auto_language: false,
            min_lid_confidence: 0.60,
            history_enabled: false,
            paste_method: PasteMethod::default(),
            restore_clipboard: false,
            sound_effects: true,
            sound_theme: SoundTheme::Builtin,
            update_channel: "stable".into(),
            auto_update_check: true,
            keep_recordings: true,
            history_retention: default_history_retention(),
            shortcut_mode: default_shortcut_mode(),
            low_cpu: false,
            compute_device: default_compute_device(),
            vocabulary: Vec::new(),
            live_typing: false,
            show_overlay_text: true,
            mixed_languages: false,
            secondary_pack_id: None,
            secondary_language: None,
            overlay_style: OverlayStyle::HexHud,
            overlay_x: None,
            overlay_y: None,
            idle_unload_secs: 60,
            threads: 4,
            shortcut: "Ctrl+Space".into(),
            autostart: false,
            start_minimized: false,
            input_device: None,
            #[cfg(target_os = "macos")]
            onboarding_completed: false,
        }
    }
}

pub fn default_history_retention() -> String {
    "week".into()
}

pub fn default_shortcut_mode() -> String {
    "toggle".into()
}

pub fn default_compute_device() -> String {
    "cpu".into()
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
    let mut settings: AppSettings = serde_json::from_str(&raw).unwrap_or_default();
    settings.idle_unload_secs = settings.idle_unload_secs.clamp(30, 3600);
    settings.threads = settings.threads.clamp(1, 16);
    settings.min_lid_confidence = settings.min_lid_confidence.clamp(0.1, 0.99);
    if !settings.overlay_style.is_kept() {
        settings.overlay_style = OverlayStyle::HexHud;
    }
    if settings.shortcut == "Super+O" {
        settings.shortcut = "Ctrl+Space".into();
    }
    if !matches!(
        settings.history_retention.as_str(),
        "day" | "week" | "month" | "forever"
    ) {
        settings.history_retention = default_history_retention();
    }
    if !matches!(settings.shortcut_mode.as_str(), "toggle" | "hold") {
        settings.shortcut_mode = default_shortcut_mode();
    }
    if settings.compute_device.trim().is_empty() {
        settings.compute_device = default_compute_device();
    }
    settings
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
