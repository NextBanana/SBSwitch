//! Parses hotkey specifications such as "Ctrl+Alt+S" into modifiers and a
//! virtual key code.
//!
//! `RegisterHotKey` is used on purpose, and *not* a global low-level keyboard
//! hook: hooks observe every keystroke system-wide and are the main reason
//! small tray tools get flagged by anti-malware software.

use winapi::um::winuser::{
    MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN, VK_DELETE, VK_DOWN, VK_END, VK_ESCAPE,
    VK_F1, VK_HOME, VK_INSERT, VK_LEFT, VK_NEXT, VK_NUMPAD0, VK_PAUSE, VK_PRIOR, VK_RIGHT,
    VK_SCROLL, VK_SPACE, VK_TAB, VK_UP,
};

/// Result: (modifier mask, virtual key code).
pub fn parse(spec: &str) -> Option<(u32, u32)> {
    let spec = spec.trim();
    if spec.is_empty() {
        return None;
    }

    let mut mods = MOD_NOREPEAT as u32;
    let mut key: Option<u32> = None;

    for raw in spec.split('+') {
        let token = raw.trim().to_ascii_lowercase();
        if token.is_empty() {
            continue;
        }
        match token.as_str() {
            "ctrl" | "control" | "strg" => mods |= MOD_CONTROL as u32,
            "alt" => mods |= MOD_ALT as u32,
            "shift" | "umschalt" => mods |= MOD_SHIFT as u32,
            "win" | "super" | "meta" => mods |= MOD_WIN as u32,
            other => key = vk_from_name(other),
        }
    }

    let vk = key?;
    // A hotkey without a modifier would swallow that key system-wide.
    if mods == MOD_NOREPEAT as u32 && !is_safe_standalone(vk) {
        return None;
    }
    Some((mods, vk))
}

/// Keys that may be bound without a modifier without crippling the system.
fn is_safe_standalone(vk: u32) -> bool {
    vk == VK_PAUSE as u32 || vk == VK_SCROLL as u32
}

/// German key names are accepted alongside the English ones, since Windows
/// labels them that way on a German keyboard layout.
fn vk_from_name(name: &str) -> Option<u32> {
    // F1 - F24
    if let Some(rest) = name.strip_prefix('f') {
        if let Ok(n) = rest.parse::<u32>() {
            if (1..=24).contains(&n) {
                return Some(VK_F1 as u32 + n - 1);
            }
        }
    }
    // Numeric keypad
    if let Some(rest) = name.strip_prefix("numpad") {
        if let Ok(n) = rest.parse::<u32>() {
            if n <= 9 {
                return Some(VK_NUMPAD0 as u32 + n);
            }
        }
    }
    // Single character: A-Z and 0-9 match their ASCII code.
    if name.len() == 1 {
        let c = name.chars().next()?.to_ascii_uppercase();
        if c.is_ascii_alphanumeric() {
            return Some(c as u32);
        }
    }

    let vk = match name {
        "space" | "leertaste" => VK_SPACE,
        "tab" => VK_TAB,
        "esc" | "escape" => VK_ESCAPE,
        "pause" | "break" => VK_PAUSE,
        "scroll" | "scrolllock" => VK_SCROLL,
        "insert" | "ins" => VK_INSERT,
        "delete" | "del" | "entf" => VK_DELETE,
        "home" | "pos1" => VK_HOME,
        "end" | "ende" => VK_END,
        "pageup" | "pgup" | "prior" | "bildauf" => VK_PRIOR,
        "pagedown" | "pgdn" | "next" | "bildab" => VK_NEXT,
        "left" | "links" => VK_LEFT,
        "right" | "rechts" => VK_RIGHT,
        "up" | "hoch" => VK_UP,
        "down" | "runter" => VK_DOWN,
        _ => return None,
    };
    Some(vk as u32)
}
