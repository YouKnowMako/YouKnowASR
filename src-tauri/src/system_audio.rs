use std::sync::Mutex;

#[cfg(target_os = "windows")]
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;

static MUTED_BY_US: Mutex<Option<bool>> = Mutex::new(None);

#[cfg(target_os = "windows")]
fn with_endpoint<T>(f: impl FnOnce(&IAudioEndpointVolume) -> T) -> Option<T> {
    use windows::Win32::Media::Audio::{eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED};
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
        let endpoint: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None).ok()?;
        Some(f(&endpoint))
    }
}

#[cfg(target_os = "windows")]
pub fn mute_system_audio() -> bool {
    let mut guard = match MUTED_BY_US.lock() {
        Ok(g) => g,
        Err(_) => return false,
    };
    if guard.is_some() {
        return true;
    }
    let was_muted = with_endpoint(|endpoint| unsafe {
        let muted = endpoint.GetMute().map(|m| m.as_bool()).unwrap_or(true);
        if !muted {
            let _ = endpoint.SetMute(true, std::ptr::null());
        }
        muted
    });
    match was_muted {
        Some(false) => {
            *guard = Some(false);
            true
        }
        Some(true) => {
            *guard = Some(true);
            true
        }
        None => false,
    }
}

#[cfg(target_os = "windows")]
pub fn restore_system_audio() {
    let mut guard = match MUTED_BY_US.lock() {
        Ok(g) => g,
        Err(_) => return,
    };
    let Some(was_muted) = guard.take() else {
        return;
    };
    if !was_muted {
        with_endpoint(|endpoint| unsafe {
            let _ = endpoint.SetMute(false, std::ptr::null());
        });
    }
}

#[cfg(target_os = "linux")]
fn run(cmd: &str, args: &[&str]) -> Option<String> {
    let output = std::process::Command::new(cmd).args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&output.stdout).to_string())
}

#[cfg(target_os = "linux")]
fn linux_get_mute() -> Option<bool> {
    if let Some(out) = run("wpctl", &["get-volume", "@DEFAULT_AUDIO_SINK@"]) {
        return Some(out.contains("[MUTED]"));
    }
    if let Some(out) = run("pactl", &["get-sink-mute", "@DEFAULT_SINK@"]) {
        let lower = out.to_lowercase();
        if lower.contains("yes") {
            return Some(true);
        }
        if lower.contains("no") {
            return Some(false);
        }
    }
    None
}

#[cfg(target_os = "linux")]
fn linux_set_mute(muted: bool) {
    if run("wpctl", &["set-mute", "@DEFAULT_AUDIO_SINK@", if muted { "1" } else { "0" }]).is_some() {
        return;
    }
    let _ = run("pactl", &["set-sink-mute", "@DEFAULT_SINK@", if muted { "1" } else { "0" }]);
}

#[cfg(target_os = "linux")]
pub fn mute_system_audio() -> bool {
    let mut guard = match MUTED_BY_US.lock() {
        Ok(g) => g,
        Err(_) => return false,
    };
    if guard.is_some() {
        return true;
    }
    let Some(was_muted) = linux_get_mute() else {
        return false;
    };
    if !was_muted {
        linux_set_mute(true);
    }
    *guard = Some(was_muted);
    true
}

#[cfg(target_os = "linux")]
pub fn restore_system_audio() {
    let mut guard = match MUTED_BY_US.lock() {
        Ok(g) => g,
        Err(_) => return,
    };
    let Some(was_muted) = guard.take() else {
        return;
    };
    if !was_muted {
        linux_set_mute(false);
    }
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
pub fn mute_system_audio() -> bool {
    false
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
pub fn restore_system_audio() {}
