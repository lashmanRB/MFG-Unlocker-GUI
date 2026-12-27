use rune::{Key, KeyEvent, Mods, PhysicalKeyCode, Tx};

pub fn physical_vk(key: PhysicalKeyCode) -> Option<u16> {
    use PhysicalKeyCode::*;
    Some(match key {
        KeyA => 0x41, KeyB => 0x42, KeyC => 0x43, KeyD => 0x44, KeyE => 0x45,
        KeyF => 0x46, KeyG => 0x47, KeyH => 0x48, KeyI => 0x49, KeyJ => 0x4A,
        KeyK => 0x4B, KeyL => 0x4C, KeyM => 0x4D, KeyN => 0x4E, KeyO => 0x4F,
        KeyP => 0x50, KeyQ => 0x51, KeyR => 0x52, KeyS => 0x53, KeyT => 0x54,
        KeyU => 0x55, KeyV => 0x56, KeyW => 0x57, KeyX => 0x58, KeyY => 0x59,
        KeyZ => 0x5A,
        Digit0 => 0x30, Digit1 => 0x31, Digit2 => 0x32, Digit3 => 0x33,
        Digit4 => 0x34, Digit5 => 0x35, Digit6 => 0x36, Digit7 => 0x37,
        Digit8 => 0x38, Digit9 => 0x39,
        F1 => 0x70, F2 => 0x71, F3 => 0x72, F4 => 0x73, F5 => 0x74, F6 => 0x75,
        F7 => 0x76, F8 => 0x77, F9 => 0x78, F10 => 0x79, F11 => 0x7A, F12 => 0x7B,
        F13 => 0x7C, F14 => 0x7D, F15 => 0x7E, F16 => 0x7F, F17 => 0x80,
        F18 => 0x81, F19 => 0x82, F20 => 0x83, F21 => 0x84, F22 => 0x85,
        F23 => 0x86, F24 => 0x87,
        Backspace => 0x08, Tab => 0x09, Enter => 0x0D, Escape => 0x1B, Space => 0x20,
        PageUp => 0x21, PageDown => 0x22, End => 0x23, Home => 0x24,
        ArrowLeft => 0x25, ArrowUp => 0x26, ArrowRight => 0x27, ArrowDown => 0x28,
        Insert => 0x2D, Delete => 0x2E, CapsLock => 0x14, Pause => 0x13,
        PrintScreen => 0x2C, ContextMenu => 0x5D,
        Semicolon => 0xBA, Equal => 0xBB, Comma => 0xBC, Minus => 0xBD,
        Period => 0xBE, Slash => 0xBF, Backquote => 0xC0, BracketLeft => 0xDB,
        Backslash => 0xDC, BracketRight => 0xDD, Quote => 0xDE,
        NumLock => 0x90, Numpad0 => 0x60, Numpad1 => 0x61, Numpad2 => 0x62,
        Numpad3 => 0x63, Numpad4 => 0x64, Numpad5 => 0x65, Numpad6 => 0x66,
        Numpad7 => 0x67, Numpad8 => 0x68, Numpad9 => 0x69,
        NumpadMultiply | NumpadStar => 0x6A, NumpadAdd => 0x6B,
        NumpadSubtract => 0x6D, NumpadDecimal => 0x6E, NumpadDivide => 0x6F,
        _ => return None,
    })
}

pub fn vk_from_event(ev: &KeyEvent, tx: &Tx) -> Option<u16> {
    if let Some(code) = tx.physical_key().and_then(physical_vk) {
        return Some(code);
    }
    match &ev.key {
        Key::Function(n) if (1..=24).contains(n) => Some(0x70 + u16::from(*n) - 1),
        Key::Text(t) if t == " " => Some(0x20),
        Key::Text(t) if t.chars().count() == 1 => {
            let ch = t.chars().next()?.to_ascii_uppercase();
            if ch.is_ascii_uppercase() || ch.is_ascii_digit() {
                Some(u16::from(ch as u8))
            } else {
                None
            }
        }
        Key::Enter => Some(0x0D),
        Key::Backspace => Some(0x08),
        Key::Tab => Some(0x09),
        Key::Delete => Some(0x2E),
        Key::Home => Some(0x24),
        Key::End => Some(0x23),
        Key::PageUp => Some(0x21),
        Key::PageDown => Some(0x22),
        Key::Left => Some(0x25),
        Key::Up => Some(0x26),
        Key::Right => Some(0x27),
        Key::Down => Some(0x28),
        _ => None,
    }
}

pub fn keybind_value(code: u16, mods: Mods) -> String {
    let mut parts = Vec::new();
    if mods.ctrl || mods.cmd {
        parts.push("Ctrl".to_string());
    }
    if mods.shift {
        parts.push("Shift".to_string());
    }
    if mods.alt {
        parts.push("Alt".to_string());
    }
    parts.push(format!("0x{code:02X}"));
    parts.join("+")
}

fn chord(value: &str) -> Option<(u32, u8)> {
    let mut parts = value.split('+').map(str::trim);
    let key = parts.next_back()?.to_ascii_lowercase();
    let code = if let Some(hex) = key.strip_prefix("0x") {
        u32::from_str_radix(hex, 16).ok()?
    } else if let Ok(code) = key.parse::<u32>() {
        code
    } else {
        (1..=255).find(|n| vk_label_for_code(*n).eq_ignore_ascii_case(&key))?
    };
    let mut mods = 0;
    for part in parts {
        mods |= match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => 1,
            "shift" => 2,
            "alt" => 4,
            _ => return None,
        };
    }
    Some((code, mods))
}

pub(super) fn conflict(form: &crate::model::GameSettings, action: &str, value: &str) -> Option<&'static str> {
    let binding = |key: &str, raw: &str| {
        if key == "toggle-key" && raw.trim().is_empty() {Some((8, 0))} else {chord(raw)}
    };
    let proposed = binding(action, value)?;
    super::fields::all().iter().find(|f| {
        f.key != action && matches!(f.control, super::fields::Control::Hotkey)
            && binding(f.key, &f.raw(form)) == Some(proposed)
    }).map(|f| f.label)
}

pub fn combo_label(value: &str) -> String {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let parts: Vec<&str> = trimmed.split('+').collect();
    let key = parts[parts.len() - 1];
    let code = if let Some(hex) = key.strip_prefix("0x").or_else(|| key.strip_prefix("0X")) {
        u32::from_str_radix(hex, 16).ok()
    } else {
        key.parse::<u32>().ok()
    };
    let Some(code) = code else { return trimmed.to_string() };
    let mut names: Vec<String> = parts[..parts.len() - 1]
        .iter()
        .map(|part| match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => "Ctrl".to_string(),
            "shift" => "Shift".to_string(),
            "alt" => "Alt".to_string(),
            _ => (*part).to_string(),
        })
        .collect();
    names.push(vk_label_for_code(code));
    names.join(" + ")
}

pub fn vk_label(value: &str) -> String {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if is_vk_code(trimmed) {
        if let Ok(code) = trimmed.parse::<u32>() {
            return vk_label_for_code(code);
        }
    }
    trimmed.to_string()
}

fn vk_label_for_code(code: u32) -> String {
    match code {
        5 => "Mouse 4".into(),
        6 => "Mouse 5".into(),
        8 => "Backspace".into(),
        9 => "Tab".into(),
        13 => "Enter".into(),
        16 => "Shift".into(),
        17 => "Ctrl".into(),
        18 => "Alt".into(),
        19 => "Pause".into(),
        20 => "Caps Lock".into(),
        27 => "Escape".into(),
        32 => "Space".into(),
        33 => "Page Up".into(),
        34 => "Page Down".into(),
        35 => "End".into(),
        36 => "Home".into(),
        37 => "Left".into(),
        38 => "Up".into(),
        39 => "Right".into(),
        40 => "Down".into(),
        45 => "Insert".into(),
        46 => "Delete".into(),
        91 => "Left Win".into(),
        92 => "Right Win".into(),
        106 => "Numpad *".into(),
        107 => "Numpad +".into(),
        108 => "Numpad ,".into(),
        109 => "Numpad -".into(),
        110 => "Numpad .".into(),
        111 => "Numpad /".into(),
        186 => ";".into(),
        187 => "=".into(),
        188 => ",".into(),
        189 => "-".into(),
        190 => ".".into(),
        191 => "/".into(),
        192 => "`".into(),
        219 => "[".into(),
        220 => "\\".into(),
        221 => "]".into(),
        222 => "'".into(),
        48..=57 => char::from_u32(code).map(|c| c.to_string()).unwrap_or_default(),
        65..=90 => char::from_u32(code).map(|c| c.to_string()).unwrap_or_default(),
        96..=105 => format!("Numpad {}", code - 96),
        112..=135 => format!("F{}", code - 111),
        _ => format!("VK {code}"),
    }
}

pub fn is_vk_code(value: &str) -> bool {
    let trimmed = value.trim();
    !trimmed.is_empty() && trimmed.chars().all(|c| c.is_ascii_digit())
}
