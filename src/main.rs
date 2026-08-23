#![windows_subsystem = "windows"]
//! SBSwitch - a tray tool for switching between the speaker and headphone
//! output of a Creative Sound Blaster Z-series card.
//!
//! Unlike the old SBZ Switcher, the driver is addressed directly through its
//! SoundCore COM interface. The Creative control panel neither has to be
//! running nor installed, and no mouse clicks are simulated.

mod autostart;
mod config;
mod device;
mod hotkey;
mod theme;
mod tray;
mod util;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::Duration;

use winapi::shared::minwindef::{LPARAM, LRESULT, UINT, WPARAM};
use winapi::shared::windef::HWND;
use winapi::um::errhandlingapi::GetLastError;
use winapi::um::libloaderapi::GetModuleHandleW;
use winapi::um::shellapi::ShellExecuteW;
use winapi::um::synchapi::CreateMutexW;
use winapi::um::winbase::SetDllDirectoryW;
use winapi::um::winnt::LPCWSTR;
use winapi::um::winuser::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, PostMessageW, PostQuitMessage,
    RegisterClassW, RegisterHotKey, RegisterWindowMessageW, SetProcessDPIAware, TranslateMessage,
    UnregisterHotKey, CW_USEDEFAULT, MSG, SW_SHOWNORMAL, WM_APP, WM_COMMAND, WM_CONTEXTMENU,
    WM_DESTROY, WM_DISPLAYCHANGE, WM_HOTKEY, WM_LBUTTONDBLCLK, WM_RBUTTONUP, WM_SETTINGCHANGE,
    WNDCLASSW, WS_OVERLAPPED,
};

use crate::config::Config;
use crate::device::Output;
use crate::tray::{
    Tray, CMD_AUTOSTART, CMD_CONFIG, CMD_CONTROL_PANEL, CMD_EXIT, CMD_HEADPHONES, CMD_SPEAKERS,
};
use crate::util::{message_box, wide};

// --- Private window messages ------------------------------------------------
const WM_TRAY: UINT = WM_APP + 1;
/// wParam: 0 = headphones, 1 = speakers
const WM_STATE: UINT = WM_APP + 2;
const WM_SWITCH_FAILED: UINT = WM_APP + 3;

const HOTKEY_ID: i32 = 1;
const APP_NAME: &str = "SBSwitch";

// --- Global state -----------------------------------------------------------
static LAST_ERROR: OnceLock<Mutex<String>> = OnceLock::new();
static DEVICE_ID: OnceLock<Option<String>> = OnceLock::new();
static TASKBAR_CREATED: OnceLock<UINT> = OnceLock::new();
/// Keeps switch operations from overlapping. Without it, frantic double clicks
/// would fire concurrent COM calls against the same card, with no guaranteed
/// ordering.
static SWITCHING: AtomicBool = AtomicBool::new(false);

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

struct App {
    hwnd: HWND,
    cfg: Config,
    cfg_path: PathBuf,
    current: Option<Output>,
    tray: Tray,
}

impl App {
    fn tooltip(&self) -> String {
        match self.current {
            Some(o) => format!("{} – {}", APP_NAME, o.label()),
            None => format!("{} – starting up…", APP_NAME),
        }
    }

    fn refresh_tray(&mut self) {
        let tip = self.tooltip();
        self.tray.show(self.current, &tip);
    }
}

/// Accesses the app state without panicking when a borrow is already active.
/// That can happen when Windows delivers further messages while a modal loop
/// (menu, balloon) is running.
fn with_app_mut<F: FnOnce(&mut App)>(f: F) {
    APP.with(|a| {
        if let Ok(mut slot) = a.try_borrow_mut() {
            if let Some(app) = slot.as_mut() {
                f(app);
            }
        }
    });
}

fn set_error(text: String) {
    if let Ok(mut guard) = LAST_ERROR.get_or_init(|| Mutex::new(String::new())).lock() {
        *guard = text;
    }
}

fn take_error() -> String {
    LAST_ERROR
        .get_or_init(|| Mutex::new(String::new()))
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default()
}

/// Resolves the device id once: first from the configuration, otherwise by
/// looking for a card whose interface name contains "Sound Blaster". Only then
/// does SBSwitch fall back to the Windows default device.
fn device_id(cfg: &Config) -> Option<String> {
    DEVICE_ID
        .get_or_init(|| {
            cfg.device()
                .map(|s| s.to_string())
                .or_else(device::find_sound_blaster)
        })
        .clone()
}

fn volume_for(cfg: &Config, output: Output) -> Option<u32> {
    match output {
        Output::Speakers => cfg.speakers.volume,
        Output::Headphones => cfg.headphones.volume,
    }
}

// ---------------------------------------------------------------------------
// Background threads
// ---------------------------------------------------------------------------

fn post(hwnd_raw: usize, msg: UINT, wparam: WPARAM) {
    unsafe { PostMessageW(hwnd_raw as HWND, msg, wparam, 0) };
}

/// Determines the initial state, forces the startup mode if configured, and
/// then permanently watches for changes made outside of SBSwitch.
fn spawn_worker(hwnd_raw: usize, cfg: Config) {
    let spawned = thread::Builder::new()
        .name("sbswitch-watch".into())
        .spawn(move || {
            let device = device_id(&cfg);

            // Right after logon the audio driver is often not ready yet.
            // Instead of a fixed wait (SBZ Switcher used 10 s), retry.
            let mut state: Option<Output> = None;
            for attempt in 0..40 {
                match device::current(device.as_deref()) {
                    Ok(o) => {
                        state = Some(o);
                        break;
                    }
                    Err(e) => {
                        set_error(e.to_string());
                        thread::sleep(Duration::from_millis(if attempt < 5 { 500 } else { 2000 }));
                    }
                }
            }

            if state.is_none() {
                post(hwnd_raw, WM_SWITCH_FAILED, 0);
                return;
            }

            // Force the startup mode (speakers by default).
            let startup = match cfg.startup_mode.trim().to_ascii_lowercase().as_str() {
                "speakers" => Some(Output::Speakers),
                "headphones" => Some(Output::Headphones),
                _ => None,
            };
            if let Some(target) = startup {
                for _ in 0..5 {
                    match device::switch_to(
                        device.as_deref(),
                        target,
                        volume_for(&cfg, target),
                        cfg.mute_during_switch,
                    ) {
                        Ok(()) => {
                            state = Some(target);
                            break;
                        }
                        Err(e) => {
                            set_error(e.to_string());
                            thread::sleep(Duration::from_secs(2));
                        }
                    }
                }
            }

            if let Some(o) = state {
                post(hwnd_raw, WM_STATE, o.as_u32() as WPARAM);
            }

            // Listen for changes indefinitely (for example when switching in
            // the Creative control panel). No polling - the driver reports on
            // its own. Should the event stream end (driver restart), it is
            // rebuilt after a short pause.
            loop {
                let _ = device::watch_output(device.as_deref(), |o| {
                    post(hwnd_raw, WM_STATE, o.as_u32() as WPARAM);
                });
                thread::sleep(Duration::from_secs(5));
                if let Ok(o) = device::current(device.as_deref()) {
                    post(hwnd_raw, WM_STATE, o.as_u32() as WPARAM);
                }
            }
        });

    if spawned.is_err() {
        set_error("The background thread could not be started.".into());
        post(hwnd_raw, WM_SWITCH_FAILED, 0);
    }
}

/// Performs a switch in the background so the tray icon never freezes.
///
/// If a switch is already running, the new request is dropped rather than
/// queued: for a toggle, replaying the second action would only return to the
/// original state anyway.
fn spawn_switch(hwnd_raw: usize, cfg: Config, target: Output) {
    if SWITCHING.swap(true, Ordering::AcqRel) {
        return;
    }

    let spawned = thread::Builder::new()
        .name("sbswitch-set".into())
        .spawn(move || {
            let device = device_id(&cfg);
            let result = device::switch_to(
                device.as_deref(),
                target,
                volume_for(&cfg, target),
                cfg.mute_during_switch,
            );
            SWITCHING.store(false, Ordering::Release);
            match result {
                Ok(()) => post(hwnd_raw, WM_STATE, target.as_u32() as WPARAM),
                Err(e) => {
                    set_error(e.to_string());
                    post(hwnd_raw, WM_SWITCH_FAILED, 0);
                }
            }
        });

    if spawned.is_err() {
        SWITCHING.store(false, Ordering::Release);
        set_error("The background thread could not be started.".into());
        post(hwnd_raw, WM_SWITCH_FAILED, 0);
    }
}

// ---------------------------------------------------------------------------
// Window procedure
// ---------------------------------------------------------------------------

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if Some(&msg) == TASKBAR_CREATED.get() {
        // Explorer restarted - register the icon again.
        with_app_mut(|app| {
            app.tray.reload_icons();
            app.refresh_tray();
        });
        return 0;
    }

    match msg {
        WM_TRAY => {
            match lparam as UINT {
                WM_LBUTTONDBLCLK => toggle_output(),
                WM_RBUTTONUP | WM_CONTEXTMENU => show_menu(),
                _ => {}
            }
            0
        }
        WM_STATE => {
            let output = Output::from_u32(wparam as u32);
            with_app_mut(|app| {
                app.current = output;
                app.refresh_tray();
            });
            0
        }
        WM_SWITCH_FAILED => {
            let detail = take_error();
            with_app_mut(|app| {
                app.tray.balloon(
                    APP_NAME,
                    &format!("Switching failed:\n{}", first_line(&detail)),
                    true,
                );
            });
            0
        }
        WM_HOTKEY => {
            if wparam as i32 == HOTKEY_ID {
                toggle_output();
            }
            0
        }
        WM_COMMAND => {
            handle_command((wparam & 0xffff) as u32);
            0
        }
        WM_SETTINGCHANGE | WM_DISPLAYCHANGE => {
            with_app_mut(|app| {
                if app.tray.refresh_appearance() {
                    app.refresh_tray();
                }
            });
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn first_line(text: &str) -> String {
    text.lines().next().unwrap_or("Unknown error").to_string()
}

/// Copies out the window handle and configuration without holding the borrow.
fn context() -> Option<(usize, Config)> {
    APP.with(|a| {
        a.borrow()
            .as_ref()
            .map(|app| (app.hwnd as usize, app.cfg.clone()))
    })
}

fn toggle_output() {
    let current = APP.with(|a| a.borrow().as_ref().and_then(|app| app.current));
    // While the state is still unknown, switch to speakers.
    let target = current.map_or(Output::Speakers, |o| o.toggled());
    if let Some((hwnd_raw, cfg)) = context() {
        spawn_switch(hwnd_raw, cfg, target);
    }
}

fn set_output(target: Output) {
    if let Some((hwnd_raw, cfg)) = context() {
        spawn_switch(hwnd_raw, cfg, target);
    }
}

fn show_menu() {
    // Copy out everything needed so that no RefCell borrow is open while
    // TrackPopupMenu runs (see tray::context_menu).
    let info = APP.with(|a| {
        a.borrow().as_ref().map(|app| {
            (
                app.hwnd as usize,
                app.current,
                !app.cfg.control_panel.trim().is_empty(),
                app.cfg_path.clone(),
                app.cfg.control_panel.clone(),
            )
        })
    });
    let Some((hwnd_raw, current, has_panel, cfg_path, panel_path)) = info else {
        return;
    };

    let cmd = tray::context_menu(
        hwnd_raw as HWND,
        current,
        autostart::is_enabled(),
        has_panel,
    );

    match cmd {
        CMD_SPEAKERS => set_output(Output::Speakers),
        CMD_HEADPHONES => set_output(Output::Headphones),
        CMD_AUTOSTART => {
            autostart::toggle();
        }
        CMD_CONTROL_PANEL => open_or_report(&panel_path),
        CMD_CONFIG => open_or_report(&cfg_path.to_string_lossy()),
        CMD_EXIT => APP.with(|a| {
            if let Some(app) = a.borrow().as_ref() {
                unsafe { winapi::um::winuser::DestroyWindow(app.hwnd) };
            }
        }),
        _ => {}
    }
}

fn handle_command(cmd: u32) {
    match cmd {
        CMD_SPEAKERS => set_output(Output::Speakers),
        CMD_HEADPHONES => set_output(Output::Headphones),
        _ => {}
    }
}

/// Opens a file with the program Windows has registered for it.
///
/// `ShellExecuteW` does not only launch files, it also handles protocol
/// handlers: `"https://..."` would start a browser, a registered custom scheme
/// could start anything. The path to the Creative control panel comes from
/// `sbswitch.toml` - a file that may sit next to the .exe. If the .exe lives in
/// a directory others can write to, that would be a convenient way to make
/// SBSwitch launch something foreign. So only real, existing files are opened.
fn open_existing_file(path: &str) -> Result<(), String> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Ok(());
    }

    let candidate = Path::new(trimmed);
    if !candidate.is_absolute() {
        return Err(format!("Not an absolute path: {}", trimmed));
    }
    if !candidate.is_file() {
        return Err(format!("File not found: {}", trimmed));
    }

    // From here it is known to be a real file - ShellExecuteW can no longer
    // interpret it as a URL or protocol handler.
    unsafe {
        ShellExecuteW(
            null_mut(),
            wide("open").as_ptr(),
            wide(trimmed).as_ptr(),
            null_mut(),
            null_mut(),
            SW_SHOWNORMAL,
        );
    }
    Ok(())
}

/// Like `open_existing_file`, but reports errors as a tray balloon.
fn open_or_report(path: &str) {
    if let Err(message) = open_existing_file(path) {
        with_app_mut(|app| app.tray.balloon(APP_NAME, &message, true));
    }
}

// ---------------------------------------------------------------------------
// Entry point
// ---------------------------------------------------------------------------

fn main() {
    harden_dll_search_path();
    unsafe { SetProcessDPIAware() };

    let args: Vec<String> = std::env::args().skip(1).collect();

    if !args.is_empty() {
        let (cfg, _) = config::load();
        std::process::exit(cli(&args, &cfg));
    }

    // Check before creating the configuration so two instances starting at the
    // same time do not write to the same file.
    if already_running() {
        return;
    }

    let (cfg, cfg_path) = config::load();
    gui(cfg, cfg_path);
}

/// Removes the current working directory from the DLL search order.
///
/// When SBSwitch is started through a shortcut with a working directory set, or
/// straight out of a downloads folder, a planted DLL there could be found ahead
/// of the real one in System32.
///
/// `SetDllDirectoryW` is used deliberately rather than the stricter
/// `SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32)`: the latter would
/// also restrict how the dependencies of `CtSndCr.dll` are resolved - the very
/// Creative COM library this program needs, which loads its neighbouring DLLs
/// from its own installation directory. The risk of breaking the core function
/// would outweigh the gain.
fn harden_dll_search_path() {
    unsafe { SetDllDirectoryW(wide("").as_ptr()) };
}

/// `true` when a tray instance is already running.
fn already_running() -> bool {
    let name = wide("Local\\SBSwitch_SingleInstance");
    unsafe {
        let handle = CreateMutexW(null_mut(), 0, name.as_ptr());
        // The handle is intentionally never closed: it should live for the
        // whole process lifetime. Windows cleans it up on exit.
        if handle.is_null() {
            // Mutex could not be created - better to start than not to start.
            return false;
        }
        GetLastError() == winapi::shared::winerror::ERROR_ALREADY_EXISTS
    }
}

fn gui(cfg: Config, cfg_path: PathBuf) {
    unsafe {
        let hinstance = GetModuleHandleW(null_mut());
        let class = wide("SBSwitchWindow");

        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(wnd_proc);
        wc.hInstance = hinstance;
        wc.lpszClassName = class.as_ptr();
        if RegisterClassW(&wc) == 0
            && GetLastError() != winapi::shared::winerror::ERROR_CLASS_ALREADY_EXISTS
        {
            message_box(APP_NAME, "The window class could not be registered.", true);
            return;
        }

        // Deliberately a normal window that is simply never shown, rather than
        // a message-only window: only this way do broadcasts such as
        // "TaskbarCreated" and WM_SETTINGCHANGE arrive.
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            wide(APP_NAME).as_ptr(),
            WS_OVERLAPPED,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            0,
            0,
            null_mut(),
            null_mut(),
            hinstance,
            null_mut(),
        );
        if hwnd.is_null() {
            message_box(APP_NAME, "The hidden window could not be created.", true);
            return;
        }

        let _ = TASKBAR_CREATED.set(RegisterWindowMessageW(
            wide("TaskbarCreated").as_ptr() as LPCWSTR
        ));

        // Optional global hotkey.
        if let Some((mods, vk)) = hotkey::parse(&cfg.hotkey) {
            if RegisterHotKey(hwnd, HOTKEY_ID, mods, vk) == 0 {
                message_box(
                    APP_NAME,
                    &format!(
                        "The hotkey \"{}\" could not be registered.\n\
                         It is most likely already taken by another program.",
                        cfg.hotkey
                    ),
                    false,
                );
            }
        }

        let mut tray = Tray::new(hwnd, WM_TRAY);
        tray.show(None, &format!("{} – starting up…", APP_NAME));

        let worker_cfg = cfg.clone();
        APP.with(|a| {
            *a.borrow_mut() = Some(App {
                hwnd,
                cfg,
                cfg_path,
                current: None,
                tray,
            });
        });

        spawn_worker(hwnd as usize, worker_cfg);

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        UnregisterHotKey(hwnd, HOTKEY_ID);
        // Remove the tray icon cleanly (Drop takes care of it).
        APP.with(|a| {
            a.borrow_mut().take();
        });
    }
}

// ---------------------------------------------------------------------------
// Command line
// ---------------------------------------------------------------------------

const HELP: &str = "\
SBSwitch – switch a Sound Blaster Z-series card between speakers and headphones

Without arguments SBSwitch starts as a tray program.
  Double-click the icon   switch output
  Right-click             menu

Arguments:
  --speakers, -s      switch to speakers
  --headphones, -k    switch to headphones
  --toggle, -t        switch to the other output
  --status            print the active output
  --list              print all playback devices with their id
  --help, -h          this help
  --version, -V       version

The configuration lives in sbswitch.toml next to the .exe.";

fn cli(args: &[String], cfg: &Config) -> i32 {
    util::attach_console();

    let action = args[0].as_str();
    match action {
        "--help" | "-h" | "/?" => {
            println!("{}", HELP);
            return 0;
        }
        "--version" | "-V" => {
            println!("{} {}", APP_NAME, env!("CARGO_PKG_VERSION"));
            return 0;
        }
        _ => {}
    }

    let device = device_id(cfg);

    match action {
        "--list" => match device::list_devices() {
            Ok(list) => {
                for (id, interface, description) in list {
                    println!("{}\n    {} / {}\n", id, interface, description);
                }
                0
            }
            Err(e) => {
                eprintln!("Error: {}", e);
                1
            }
        },
        "--status" => match device::current(device.as_deref()) {
            Ok(o) => {
                println!("{}", o.label());
                0
            }
            Err(e) => {
                eprintln!("Error: {}", e);
                1
            }
        },
        "--speakers" | "-s" | "--headphones" | "-k" | "--toggle" | "-t" => {
            let target = match action {
                "--speakers" | "-s" => Some(Output::Speakers),
                "--headphones" | "-k" => Some(Output::Headphones),
                _ => match device::current(device.as_deref()) {
                    Ok(o) => Some(o.toggled()),
                    Err(e) => {
                        eprintln!("Error: {}", e);
                        return 1;
                    }
                },
            };
            let target = target.unwrap();
            match device::switch_to(
                device.as_deref(),
                target,
                volume_for(cfg, target),
                cfg.mute_during_switch,
            ) {
                Ok(()) => {
                    println!("{}", target.label());
                    0
                }
                Err(e) => {
                    eprintln!("Error: {}", e);
                    1
                }
            }
        }
        other => {
            eprintln!("Unknown argument: {}\n\n{}", other, HELP);
            2
        }
    }
}
