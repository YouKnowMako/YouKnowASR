#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyCombo {
    pub vk: i32,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
}

fn key_vk(name: &str) -> Option<i32> {
    let key = name.trim().to_ascii_lowercase();
    if key.len() == 1 {
        let c = key.chars().next()?;
        if c.is_ascii_alphabetic() {
            return Some(c.to_ascii_uppercase() as i32);
        }
        if c.is_ascii_digit() {
            return Some(c as i32);
        }
        if c == '`' {
            return Some(0xC0);
        }
        if c == '\\' {
            return Some(0xDC);
        }
        if c == '[' {
            return Some(0xDB);
        }
        if c == ']' {
            return Some(0xDD);
        }
        if c == ',' {
            return Some(0xBC);
        }
        if c == '=' {
            return Some(0xBB);
        }
        if c == '-' {
            return Some(0xBD);
        }
        if c == '.' {
            return Some(0xBE);
        }
        if c == '\'' {
            return Some(0xDE);
        }
        if c == ';' {
            return Some(0xBA);
        }
        if c == '/' {
            return Some(0xBF);
        }
    }
    if let Some(rest) = key.strip_prefix("numpad") {
        if let Ok(n) = rest.parse::<i32>() {
            if (0..=9).contains(&n) {
                return Some(0x60 + n);
            }
        }
    }
    if let Some(rest) = key.strip_prefix('f') {
        if let Ok(n) = rest.parse::<i32>() {
            if (1..=24).contains(&n) {
                return Some(0x6F + n);
            }
        }
    }
    let vk = match key.as_str() {
        "space" | "spacebar" => 0x20,
        "escape" | "esc" => 0x1B,
        "enter" | "return" => 0x0D,
        "tab" => 0x09,
        "backspace" => 0x08,
        "delete" | "del" => 0x2E,
        "insert" | "ins" => 0x2D,
        "home" => 0x24,
        "end" => 0x23,
        "pageup" | "pgup" => 0x21,
        "pagedown" | "pgdn" => 0x22,
        "pause" => 0x13,
        "printscreen" | "prtsc" => 0x2C,
        "scrolllock" => 0x91,
        "capslock" => 0x14,
        "numlock" => 0x90,
        "up" | "arrowup" => 0x26,
        "down" | "arrowdown" => 0x28,
        "left" | "arrowleft" => 0x25,
        "right" | "arrowright" => 0x27,
        "backquote" => 0xC0,
        "backslash" => 0xDC,
        "bracketleft" => 0xDB,
        "bracketright" => 0xDD,
        "comma" => 0xBC,
        "equal" => 0xBB,
        "minus" => 0xBD,
        "period" => 0xBE,
        "quote" => 0xDE,
        "semicolon" => 0xBA,
        "slash" => 0xBF,
        _ => return None,
    };
    Some(vk)
}

pub fn parse_accel(accel: &str) -> Option<KeyCombo> {
    let mut combo = KeyCombo {
        vk: 0,
        ctrl: false,
        alt: false,
        shift: false,
        win: false,
    };
    let mut has_key = false;
    for part in accel.split('+').map(str::trim).filter(|p| !p.is_empty()) {
        match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => combo.ctrl = true,
            "alt" | "option" => combo.alt = true,
            "shift" => combo.shift = true,
            "super" | "meta" | "win" | "windows" | "cmd" | "command" => combo.win = true,
            _ => {
                if let Some(vk) = key_vk(part) {
                    combo.vk = vk;
                    has_key = true;
                } else {
                    return None;
                }
            }
        }
    }
    has_key.then_some(combo)
}

#[cfg(target_os = "windows")]
pub fn is_combo_down(combo: &KeyCombo) -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    let down = |vk: i32| -> bool {
        (unsafe { GetAsyncKeyState(vk) } as u16 & 0x8000) != 0
    };
    let ctrl = down(0x11) || down(0xA2) || down(0xA3);
    let alt = down(0x12) || down(0xA4) || down(0xA5);
    let shift = down(0x10) || down(0xA0) || down(0xA1);
    let win = down(0x5B) || down(0x5C);
    if ctrl != combo.ctrl || alt != combo.alt || shift != combo.shift || win != combo.win {
        return false;
    }
    down(combo.vk)
}

#[cfg(not(target_os = "windows"))]
pub fn is_combo_down(_combo: &KeyCombo) -> bool {
    false
}
