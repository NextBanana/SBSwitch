//! Autostart through `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
//!
//! Deliberately per-user only (HKCU): that needs no administrator rights, and
//! the entry shows up under "Startup apps" in Task Manager where it can also be
//! disabled.

use std::ptr::null_mut;

use winapi::shared::minwindef::{DWORD, HKEY};
use winapi::um::winnt::{KEY_READ, KEY_WRITE, REG_SZ};
use winapi::um::winreg::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY_CURRENT_USER,
};

use crate::util::wide;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE_NAME: &str = "SBSwitch";

fn command_line() -> String {
    let exe = std::env::current_exe()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    format!("\"{}\"", exe)
}

/// Is the autostart entry present?
pub fn is_enabled() -> bool {
    unsafe {
        let mut hkey: HKEY = null_mut();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            wide(RUN_KEY).as_ptr(),
            0,
            KEY_READ,
            &mut hkey,
        ) != 0
        {
            return false;
        }
        let mut size: DWORD = 0;
        let rc = RegQueryValueExW(
            hkey,
            wide(VALUE_NAME).as_ptr(),
            null_mut(),
            null_mut(),
            null_mut(),
            &mut size,
        );
        RegCloseKey(hkey);
        rc == 0
    }
}

/// Adds or removes the autostart entry.
pub fn set_enabled(enabled: bool) -> bool {
    unsafe {
        let mut hkey: HKEY = null_mut();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            wide(RUN_KEY).as_ptr(),
            0,
            KEY_WRITE,
            &mut hkey,
        ) != 0
        {
            return false;
        }
        let rc = if enabled {
            let data = wide(&command_line());
            RegSetValueExW(
                hkey,
                wide(VALUE_NAME).as_ptr(),
                0,
                REG_SZ,
                data.as_ptr() as *const u8,
                (data.len() * std::mem::size_of::<u16>()) as DWORD,
            )
        } else {
            RegDeleteValueW(hkey, wide(VALUE_NAME).as_ptr())
        };
        RegCloseKey(hkey);
        rc == 0
    }
}

/// Flips the autostart state and returns the new one.
pub fn toggle() -> bool {
    let target = !is_enabled();
    set_enabled(target);
    is_enabled()
}
