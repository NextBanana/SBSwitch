//! Configuration (TOML), stored next to the .exe or in %APPDATA%\SBSwitch.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub const DEFAULT_TOML: &str = r##"# SBSwitch configuration
# Changes take effect the next time SBSwitch starts.

# Device id of the Sound Blaster card.
# Leave empty to use the Windows default playback device.
# List the available ids with:  sbswitch.exe --list
device_id = ""

# Mode forced at program start:
#   "speakers"   -> always switch to speakers (what SBZ Switcher did)
#   "headphones" -> always switch to headphones
#   "none"       -> do not switch, only show the current state
startup_mode = "speakers"

# Global hotkey for toggling, e.g. "Ctrl+Alt+S", "Alt+F9", "Ctrl+Shift+H".
# Leave empty for no hotkey.
hotkey = ""

# Briefly mute while switching (avoids a pop).
mute_during_switch = true

# Optional: path to the Creative control panel, for the
# "Open Sound Blaster Control Panel" menu entry.
# Empty hides that entry.
control_panel = 'C:\Program Files (x86)\Creative\Sound Blaster Z-Series\Sound Blaster Z-Series Control Panel\SBZ.exe'

[speakers]
# Volume in percent applied when switching to speakers.
# Comment the line out to leave the volume untouched.
# volume = 100

[headphones]
# Volume in percent applied when switching to headphones.
# volume = 20
"##;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct Config {
    pub device_id: String,
    pub startup_mode: String,
    pub hotkey: String,
    pub mute_during_switch: bool,
    pub control_panel: String,
    pub speakers: ModeConfig,
    pub headphones: ModeConfig,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct ModeConfig {
    /// Volume in percent (0-100). `None` means leave it alone.
    pub volume: Option<u32>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            device_id: String::new(),
            startup_mode: "speakers".into(),
            hotkey: String::new(),
            mute_during_switch: true,
            control_panel: String::new(),
            speakers: ModeConfig::default(),
            headphones: ModeConfig::default(),
        }
    }
}

impl Config {
    /// Device id as an `Option`; an empty string becomes `None`.
    pub fn device(&self) -> Option<&str> {
        if self.device_id.trim().is_empty() {
            None
        } else {
            Some(self.device_id.trim())
        }
    }
}

/// Determines the path of the configuration file.
///
/// Prefers `sbswitch.toml` next to the .exe (portable). If that directory is
/// not writable (for example under `C:\Program Files`),
/// `%APPDATA%\SBSwitch\sbswitch.toml` is used instead.
pub fn config_path() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let candidate = dir.join("sbswitch.toml");
            if candidate.exists() || is_writable(dir) {
                return candidate;
            }
        }
    }
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("SBSwitch").join("sbswitch.toml")
}

fn is_writable(dir: &Path) -> bool {
    // The process id is part of the name so that instances starting in
    // parallel do not delete each other's probe file.
    let probe = dir.join(format!(".sbswitch-write-test-{}", std::process::id()));
    match fs::write(&probe, b"") {
        Ok(()) => {
            let _ = fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

/// Loads the configuration, creating it with defaults on first start.
pub fn load() -> (Config, PathBuf) {
    let path = config_path();
    if !path.exists() {
        if let Some(dir) = path.parent() {
            let _ = fs::create_dir_all(dir);
        }
        let _ = fs::write(&path, DEFAULT_TOML);
    }
    let cfg = fs::read_to_string(&path)
        .ok()
        .and_then(|text| toml::from_str::<Config>(&text).ok())
        .unwrap_or_default();
    (cfg, path)
}
