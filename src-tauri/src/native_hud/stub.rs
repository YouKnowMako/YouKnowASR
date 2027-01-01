use crate::OverlayConfigPayload;
use tauri::AppHandle;

pub fn init(_app: AppHandle) {}
pub fn set_config(_cfg: OverlayConfigPayload) {}
pub fn show(_mode: &str, _label: &str) {}
pub fn hide() {}
pub fn set_partial(_committed: &str, _tentative: &str) {}
pub fn set_level(_level: f32) {}
pub fn set_loudness(_db: f32) {}
pub fn set_preview(_preview: bool) {}
pub fn selftest(_out_dir: &str) -> Result<String, String> {
    Err("native HUD self-test is Windows-only".into())
}
