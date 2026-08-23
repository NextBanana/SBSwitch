//! Small Win32 helpers.

use std::ffi::OsStr;
use std::iter::once;
use std::os::windows::ffi::OsStrExt;
use std::ptr::null_mut;

use winapi::um::winuser::{MessageBoxW, MB_ICONERROR, MB_ICONINFORMATION, MB_OK};

/// Turns a Rust string into a null-terminated UTF-16 buffer.
pub fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(once(0)).collect()
}

/// Builds a fixed-size UTF-16 array (such as `szTip`), properly null-terminated.
///
/// Returned by value because `NOTIFYICONDATAW` is `#[repr(packed)]` on 32-bit,
/// which makes references to its fields illegal.
pub fn wide_array<const N: usize>(src: &str) -> [u16; N] {
    let mut out = [0u16; N];
    let src: Vec<u16> = OsStr::new(src).encode_wide().collect();
    let n = src.len().min(N.saturating_sub(1));
    out[..n].copy_from_slice(&src[..n]);
    out
}

pub fn message_box(title: &str, text: &str, error: bool) {
    let icon = if error {
        MB_ICONERROR
    } else {
        MB_ICONINFORMATION
    };
    unsafe {
        MessageBoxW(
            null_mut(),
            wide(text).as_ptr(),
            wide(title).as_ptr(),
            MB_OK | icon,
        );
    }
}

/// Attaches to the console of the calling process so `println!` becomes visible
/// in a PowerShell or CMD window. Without this the output would stay invisible,
/// because SBSwitch is built as a GUI program (`windows_subsystem = "windows"`).
pub fn attach_console() {
    use winapi::um::fileapi::{CreateFileW, OPEN_EXISTING};
    use winapi::um::handleapi::INVALID_HANDLE_VALUE;
    use winapi::um::processenv::SetStdHandle;
    use winapi::um::winbase::{STD_ERROR_HANDLE, STD_OUTPUT_HANDLE};
    use winapi::um::wincon::{AttachConsole, ATTACH_PARENT_PROCESS};
    use winapi::um::winnt::{FILE_SHARE_WRITE, GENERIC_WRITE};

    unsafe {
        if AttachConsole(ATTACH_PARENT_PROCESS) == 0 {
            // No calling terminal (for example started by double-click).
            return;
        }
        let handle = CreateFileW(
            wide("CONOUT$").as_ptr(),
            GENERIC_WRITE,
            FILE_SHARE_WRITE,
            null_mut(),
            OPEN_EXISTING,
            0,
            null_mut(),
        );
        if handle != INVALID_HANDLE_VALUE {
            SetStdHandle(STD_OUTPUT_HANDLE, handle);
            SetStdHandle(STD_ERROR_HANDLE, handle);
        }
    }
}
