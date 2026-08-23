# SBSwitch

[![build](https://github.com/NextBanana/SBSwitch/actions/workflows/build.yml/badge.svg)](https://github.com/NextBanana/SBSwitch/actions/workflows/build.yml)

A small tray tool that switches a Creative **Sound Blaster Z-series** card
between its **speaker** and **headphone** output. A replacement for
[SBZ Switcher](https://sourceforge.net/projects/sbzswitcher/), which has been
unmaintained since 2016.

- Double-click the tray icon to switch
- Forces speakers at logon, so you never start the day with the wrong output
- Talks to the driver directly — the Creative control panel is not involved
- Single 590 KB executable, no runtime dependencies, no administrator rights

---

## Why not just keep using SBZ Switcher

SBZ Switcher is a compiled AutoHotkey script. Extracted from its PE resources,
the switching mechanism looks like this:

```autohotkey
MouseClick, left, 175*DPI, 256*DPI     ; "Speakers/Headphones" category
...
MouseClick, left, 586*DPI,  76*DPI     ; the toggle itself
```

It starts the Creative control panel, brings its window to the front and clicks
hard-coded pixel coordinates — different ones per language and driver version.
To wait out the fade-in animation it even polls pixel colours. The current state
is read from the registry
(`HKLM\...\MMDevices\Audio\Render\{GUID}\FxProperties`, value
`{77f01702-a9d1-11df-a289-000bdb7312a5},15`); it never writes there.

Hence the familiar weaknesses: the control panel has to be installed and gets
launched, your mouse pointer is hijacked, and every UI update breaks the tool.

**SBSwitch takes a different route.** It addresses the driver directly through
its SoundCore COM interface (`Device Control` / `SelectOutput`). No window, no
mouse clicks, no control panel. The hard part is done by
[sbz-switch](https://github.com/mdonoughe/sbz-switch) by Matthew Donoughe
(MIT/Apache-2.0), pulled in through a
[fork](https://github.com/NextBanana/sbz-switch/tree/sbswitch) that decouples
the library from the dependencies of its command line program.

| | SBZ Switcher | SBSwitch |
|---|---|---|
| Switching | simulated mouse clicks | direct driver call |
| Control panel required | yes | no |
| Language dependent | yes (en/de/ru hard-coded) | no |
| State detection | registry, polled every 3 s | driver events, no polling |
| Wait at logon | fixed 10 s | retries until the driver is ready |
| Hotkey | AutoHotkey hook | `RegisterHotKey` (no keyboard hook) |
| Administrator rights | no | no |

---

## Before building: one thing worth checking

SBSwitch stands or falls with your driver exposing the `SelectOutput` parameter.
Two minutes settle it:

1. Grab `sbz-switch.exe` from the
   [v4.1.0 release](https://github.com/mdonoughe/sbz-switch/releases/tag/v4.1.0)
2. In PowerShell:

```powershell
.\sbz-switch.exe dump
```

If the output contains a block like

```toml
[creative."Device Control"]
SelectOutput = 1
```

everything is in place. `1` means speakers, `0` means headphones.

If instead you get an error, or the block is missing, the driver version is
probably the culprit and a different approach would be needed.

---

## Getting a binary

Prebuilt 32-bit MSVC builds with a SHA256 sum live under
[Releases](https://github.com/NextBanana/SBSwitch/releases). Every
[Actions run](https://github.com/NextBanana/SBSwitch/actions) also produces an
`sbswitch-windows-x86` artifact.

Nothing is code-signed, so SmartScreen will complain on first launch. *More
info* → *Run anyway* gets past it.

### Building it yourself

**32-bit is mandatory**: the Creative COM library `CtSndCr.dll` is 32-bit and
cannot be loaded from a 64-bit process. `sbz-switch` stops the build with a
clear `compile_error!` otherwise.

```powershell
rustup target add i686-pc-windows-msvc
cargo build --release --target i686-pc-windows-msvc
```

Result: `target\i686-pc-windows-msvc\release\sbswitch.exe`

Prefer not to install anything? [BUILD-MSVC.md](BUILD-MSVC.md) walks through the
whole thing in the GitHub web interface — fork, repository, build, download —
without Git, Rust or Visual Studio on your own machine.

On Linux you can cross-compile with mingw-w64; `.cargo/config.toml` already has
the linker entry:

```bash
rustup target add i686-pc-windows-gnu
cargo build --release --target i686-pc-windows-gnu
```

Functionally identical, but unsigned mingw builds trip antivirus heuristics more
often. For everyday use, prefer the MSVC build.

---

## Usage

| Action | Effect |
|---|---|
| **Double-click** the tray icon | switch output |
| **Right-click** | menu: speakers / headphones / control panel / configuration / autostart / exit |
| Hotkey (optional) | switch output |

The icon shows the active output and adapts to light and dark taskbars as well
as to display scaling. Switch inside the Creative control panel and the icon
follows immediately — the driver reports the change itself, nothing is polled.

### Command line

```
sbswitch.exe --speakers      switch to speakers
sbswitch.exe --headphones    switch to headphones
sbswitch.exe --toggle        switch to the other output
sbswitch.exe --status        print the active output
sbswitch.exe --list          print all playback devices with their id
```

Handy for a Stream Deck, macro keys or scripts. If SBSwitch is running in the
tray at the same time, it notices the change and updates its icon.

---

## Configuration

`sbswitch.toml` sits next to the `.exe`. If that directory is not writable (for
example under `C:\Program Files`), `%APPDATA%\SBSwitch\sbswitch.toml` is used
instead. The file is created with defaults on first start.

```toml
# Empty = look for a card with "Sound Blaster" in its name, then fall back to
# the Windows default device. Get ids with --list.
device_id = ""

# "speakers" | "headphones" | "none"
startup_mode = "speakers"

# e.g. "Ctrl+Alt+S", "Alt+F9". Empty = no hotkey.
hotkey = ""

# Briefly mute while switching (avoids a pop).
mute_during_switch = true

control_panel = 'C:\Program Files (x86)\Creative\...\SBZ.exe'

[speakers]
# volume = 100

[headphones]
# volume = 20
```

The two `volume` lines are commented out on purpose. Uncomment them and
SBSwitch sets that volume whenever it switches — the way SBZ Switcher did with
its `SpeakersVolume` and `HeadphonesVolume` settings. Left commented out, the
volume is never touched.

Changes take effect on the next start.

---

## About the hotkey

`RegisterHotKey` is used deliberately instead of a global low-level keyboard
hook. Such a hook observes every keystroke system-wide and is the main reason
small tray tools get flagged as suspicious by anti-malware software.

The trade-off: in games running in exclusive fullscreen, `RegisterHotKey`
occasionally does not fire. Double-clicking the tray icon or calling
`sbswitch.exe --toggle` externally is more dependable there.

A hotkey without a modifier is rejected, since it would swallow that key
system-wide. `Pause` and `ScrollLock` are the exceptions.

---

## Layout

```
src/
  main.rs        entry point, CLI, hidden window, message loop, worker threads
  device.rs      driver access: read, switch, watch for changes
  tray.rs        tray icon, context menu, embedded icons
  config.rs      TOML configuration
  hotkey.rs      hotkey string -> modifiers + virtual key
  autostart.rs   HKCU\...\Run
  theme.rs       light/dark detection for the taskbar
  util.rs        UTF-16 helpers, console attachment
assets/          tray icons (16-256 px, light and dark), app icon, manifest
tools/mkicons.py regenerates every icon (needs Pillow); edit the shapes there
build.rs         embeds icon, manifest and version block into the .exe
.github/         GitHub Actions workflow (lint, MSVC build, release)
```

Switching and initialisation run on background threads, so the tray icon stays
responsive even if the driver hangs.

---

## Notes and quirks

- **A pop when switching.** That comes from the driver and happens with the
  Creative software too. `mute_during_switch = true` softens it.
- **Audio already playing.** Some programs do not cope with the endpoint format
  changing and go silent until restarted. Also a driver issue, documented in
  Creative's forums for years.
- **State is not read through `sbz_switch::dump`.** That function aborts
  entirely as soon as any single parameter of the card cannot be read — an
  unreadable equaliser value would prevent SBSwitch from detecting the active
  output at all. Upstream has fixed this but never released it. `device.rs`
  therefore walks straight to `Device Control / SelectOutput` and skips
  unreadable entries. As a side effect, a handful of COM calls replaces a
  three-digit number of them.
- **`Cargo.lock` belongs in the repository.** It pins the exact commit of the
  fork; without it builds are not reproducible. It is created by the first
  `cargo build`.
- **Build paths are rewritten before release.** Rust embeds the source path of
  every crate into the binary. For dependencies those paths are absolute and
  point into `CARGO_HOME`, which on Windows is `C:\Users\<name>\.cargo\...` —
  so a locally built `.exe` would carry the build machine's user name to
  everyone who downloads it. The workflow passes `--remap-path-prefix` and then
  verifies that no absolute path survived. Building locally without those flags
  produces a working binary, just one you would not want to publish as is.

---

## Licence

MIT or Apache-2.0, the same as `sbz-switch` it builds on. See `LICENSE-MIT`,
`LICENSE-APACHE` and `NOTICE`.
