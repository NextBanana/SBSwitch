//! Detects whether the taskbar uses the light or dark theme, via the registry.

use std::ptr::null_mut;

use winapi::shared::minwindef::{DWORD, HKEY};
use winapi::um::winnt::KEY_READ;
use winapi::um::winreg::{RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY_CURRENT_USER};

use crate::util::wide;

const PERSONALIZE: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";

/// Reads a DWORD value below HKEY_CURRENT_USER.
fn read_dword(subkey: &str, name: &str) -> Option<u32> {
    unsafe {
        let mut hkey: HKEY = null_mut();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            wide(subkey).as_ptr(),
            0,
            KEY_READ,
            &mut hkey,
        ) != 0
        {
            return None;
        }
        let mut value: DWORD = 0;
        let mut size: DWORD = std::mem::size_of::<DWORD>() as DWORD;
        let mut kind: DWORD = 0;
        let rc = RegQueryValueExW(
            hkey,
            wide(name).as_ptr(),
            null_mut(),
            &mut kind,
            &mut value as *mut DWORD as *mut u8,
            &mut size,
        );
        RegCloseKey(hkey);
        if rc == 0 {
            Some(value)
        } else {
            None
        }
    }
}

/// `true` when the taskbar is light, which calls for a dark icon.
///
/// Windows sets `SystemUsesLightTheme` = 1 for a light taskbar. If the value is
/// missing (older builds), the Windows 11 default of a dark taskbar is assumed.
pub fn is_light_taskbar() -> bool {
    read_dword(PERSONALIZE, "SystemUsesLightTheme").unwrap_or(0) == 1
}
