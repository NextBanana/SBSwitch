//! Tray icon, context menu and balloon notifications.

use std::ptr::null_mut;

use winapi::shared::minwindef::{DWORD, TRUE, UINT};
use winapi::shared::windef::{HICON, HMENU, HWND, POINT};
use winapi::um::shellapi::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_ERROR, NIIF_INFO, NIM_ADD,
    NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
};
use winapi::um::winuser::{
    AppendMenuW, CreateIconFromResourceEx, CreatePopupMenu, DestroyIcon, DestroyMenu, GetCursorPos,
    GetSystemMetrics, PostMessageW, SetForegroundWindow, TrackPopupMenu, LR_DEFAULTCOLOR,
    MF_CHECKED, MF_SEPARATOR, MF_STRING, SM_CXSMICON, SM_CYSMICON, TPM_LEFTALIGN, TPM_RETURNCMD,
    TPM_RIGHTBUTTON, WM_NULL,
};

use crate::device::Output;
use crate::util::{wide, wide_array};

// --- Embedded icons ---------------------------------------------------------
// "dark"  = light symbol for a dark taskbar
// "light" = dark symbol for a light taskbar
static SPEAKER_DARK: &[u8] = include_bytes!("../assets/speaker_dark.ico");
static SPEAKER_LIGHT: &[u8] = include_bytes!("../assets/speaker_light.ico");
static HEADPHONE_DARK: &[u8] = include_bytes!("../assets/headphone_dark.ico");
static HEADPHONE_LIGHT: &[u8] = include_bytes!("../assets/headphone_light.ico");

/// Menu commands (ids for `TPM_RETURNCMD` and `WM_COMMAND`).
pub const CMD_SPEAKERS: u32 = 101;
pub const CMD_HEADPHONES: u32 = 102;
pub const CMD_AUTOSTART: u32 = 103;
pub const CMD_CONTROL_PANEL: u32 = 104;
pub const CMD_CONFIG: u32 = 105;
pub const CMD_EXIT: u32 = 106;

/// Loads an icon from embedded .ico bytes at the requested size.
///
/// The ICONDIR entry closest to the target size is picked, which keeps the icon
/// crisp at 150 % or 200 % scaling instead of upscaling the 16 px version.
fn icon_from_bytes(data: &'static [u8], cx: i32, cy: i32) -> HICON {
    if data.len() < 6 {
        return null_mut();
    }
    let count = u16::from_le_bytes([data[4], data[5]]) as usize;

    let mut best: Option<(i32, usize, u32)> = None; // (score, offset, length)
    for i in 0..count {
        let e = 6 + i * 16;
        if e + 16 > data.len() {
            break;
        }
        let w = if data[e] == 0 { 256 } else { data[e] as i32 };
        let h = if data[e + 1] == 0 {
            256
        } else {
            data[e + 1] as i32
        };
        let len = u32::from_le_bytes([data[e + 8], data[e + 9], data[e + 10], data[e + 11]]);
        let off =
            u32::from_le_bytes([data[e + 12], data[e + 13], data[e + 14], data[e + 15]]) as usize;
        if off + len as usize > data.len() {
            continue;
        }
        // Exact matches win; upscaling is penalised slightly.
        let diff = (w - cx).abs() + (h - cy).abs();
        let score = if w >= cx { diff } else { diff + 1 };
        if best.is_none_or(|(b, _, _)| score < b) {
            best = Some((score, off, len));
        }
    }

    match best {
        Some((_, off, len)) => unsafe {
            CreateIconFromResourceEx(
                data[off..].as_ptr() as *mut u8,
                len,
                TRUE,
                0x0003_0000, // icon resource version
                cx,
                cy,
                LR_DEFAULTCOLOR,
            )
        },
        None => null_mut(),
    }
}

/// Manages the icon in the taskbar.
pub struct Tray {
    hwnd: HWND,
    callback: UINT,
    speaker: HICON,
    headphone: HICON,
    light_theme: bool,
    icon_size: i32,
    added: bool,
}

impl Tray {
    pub fn new(hwnd: HWND, callback: UINT) -> Tray {
        let mut tray = Tray {
            hwnd,
            callback,
            speaker: null_mut(),
            headphone: null_mut(),
            light_theme: crate::theme::is_light_taskbar(),
            icon_size: 0,
            added: false,
        };
        tray.reload_icons();
        tray
    }

    /// Reloads the icons to match the current light/dark mode.
    pub fn reload_icons(&mut self) {
        let cx = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16);
        let cy = unsafe { GetSystemMetrics(SM_CYSMICON) }.max(16);
        self.icon_size = cx;

        let (spk, hdp) = if self.light_theme {
            (SPEAKER_LIGHT, HEADPHONE_LIGHT)
        } else {
            (SPEAKER_DARK, HEADPHONE_DARK)
        };

        let old = (self.speaker, self.headphone);
        self.speaker = icon_from_bytes(spk, cx, cy);
        self.headphone = icon_from_bytes(hdp, cx, cy);
        unsafe {
            if !old.0.is_null() {
                DestroyIcon(old.0);
            }
            if !old.1.is_null() {
                DestroyIcon(old.1);
            }
        }
    }

    /// Checks the taskbar theme and the icon size and reloads the icons if
    /// needed. `true` when something changed.
    ///
    /// The size is checked too because `SM_CXSMICON` depends on scaling: after
    /// a display settings change, an icon still loaded at the old size would
    /// look blurry.
    pub fn refresh_appearance(&mut self) -> bool {
        let light = crate::theme::is_light_taskbar();
        let size = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16);
        if light == self.light_theme && size == self.icon_size {
            return false;
        }
        self.light_theme = light;
        self.reload_icons();
        true
    }

    fn base(&self) -> NOTIFYICONDATAW {
        let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as DWORD;
        nid.hWnd = self.hwnd;
        nid.uID = 1;
        nid
    }

    fn icon_for(&self, output: Option<Output>) -> HICON {
        match output {
            Some(Output::Headphones) => self.headphone,
            _ => self.speaker,
        }
    }

    /// Adds the icon or updates it.
    pub fn show(&mut self, output: Option<Output>, tip: &str) {
        let mut nid = self.base();
        nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        nid.uCallbackMessage = self.callback;
        nid.hIcon = self.icon_for(output);
        nid.szTip = wide_array(tip);

        let msg = if self.added { NIM_MODIFY } else { NIM_ADD };
        if unsafe { Shell_NotifyIconW(msg, &mut nid) } != 0 {
            self.added = true;
            return;
        }

        // NIM_MODIFY fails when the icon no longer exists (for example after
        // an Explorer crash) - in that case add it again.
        if self.added {
            self.added = false;
            let mut nid = self.base();
            nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
            nid.uCallbackMessage = self.callback;
            nid.hIcon = self.icon_for(output);
            nid.szTip = wide_array(tip);
            if unsafe { Shell_NotifyIconW(NIM_ADD, &mut nid) } != 0 {
                self.added = true;
            }
        }
    }

    /// Shows a balloon notification on the tray icon.
    pub fn balloon(&self, title: &str, text: &str, error: bool) {
        if !self.added {
            return;
        }
        let mut nid = self.base();
        nid.uFlags = NIF_INFO;
        nid.szInfo = wide_array(text);
        nid.szInfoTitle = wide_array(title);
        nid.dwInfoFlags = if error { NIIF_ERROR } else { NIIF_INFO };
        unsafe { Shell_NotifyIconW(NIM_MODIFY, &mut nid) };
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        if self.added {
            let mut nid = self.base();
            unsafe { Shell_NotifyIconW(NIM_DELETE, &mut nid) };
        }
        unsafe {
            if !self.speaker.is_null() {
                DestroyIcon(self.speaker);
            }
            if !self.headphone.is_null() {
                DestroyIcon(self.headphone);
            }
        }
    }
}

/// Shows the context menu and returns the chosen command id (0 = cancelled).
///
/// Deliberately a free function rather than a method on `Tray`:
/// `TrackPopupMenu` runs its own modal message loop. While that loop is active,
/// further messages are dispatched to `wnd_proc` - a RefCell borrow on the app
/// state held across it would panic.
pub fn context_menu(
    hwnd: HWND,
    current: Option<Output>,
    autostart_on: bool,
    show_control_panel: bool,
) -> u32 {
    unsafe {
        let menu: HMENU = CreatePopupMenu();
        if menu.is_null() {
            return 0;
        }

        let check = |o: Output| {
            if current == Some(o) {
                MF_CHECKED
            } else {
                0
            }
        };

        AppendMenuW(
            menu,
            MF_STRING | check(Output::Speakers),
            CMD_SPEAKERS as usize,
            wide("&Speakers").as_ptr(),
        );
        AppendMenuW(
            menu,
            MF_STRING | check(Output::Headphones),
            CMD_HEADPHONES as usize,
            wide("&Headphones").as_ptr(),
        );
        AppendMenuW(menu, MF_SEPARATOR, 0, null_mut());

        if show_control_panel {
            AppendMenuW(
                menu,
                MF_STRING,
                CMD_CONTROL_PANEL as usize,
                wide("Open Sound Blaster Control Panel").as_ptr(),
            );
        }
        AppendMenuW(
            menu,
            MF_STRING,
            CMD_CONFIG as usize,
            wide("Open configuration").as_ptr(),
        );
        AppendMenuW(
            menu,
            MF_STRING | if autostart_on { MF_CHECKED } else { 0 },
            CMD_AUTOSTART as usize,
            wide("Start with Windows").as_ptr(),
        );
        AppendMenuW(menu, MF_SEPARATOR, 0, null_mut());
        AppendMenuW(menu, MF_STRING, CMD_EXIT as usize, wide("E&xit").as_ptr());

        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        // Without SetForegroundWindow the menu stays open after clicking elsewhere.
        SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(
            menu,
            TPM_RIGHTBUTTON | TPM_LEFTALIGN | TPM_RETURNCMD,
            pt.x,
            pt.y,
            0,
            hwnd,
            null_mut(),
        ) as u32;
        PostMessageW(hwnd, WM_NULL, 0, 0);
        DestroyMenu(menu);
        cmd
    }
}
