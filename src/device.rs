//! Access to the Sound Blaster card through the SoundCore COM interface.
//!
//! Only the driver is addressed (parameter `Device Control / SelectOutput`).
//! The Creative control panel neither has to be running nor installed, and no
//! mouse clicks are simulated.

use std::error::Error;
use std::ffi::{OsStr, OsString};
use std::ptr::null_mut;

use indexmap::IndexMap;
use sbz_switch::media::DeviceEnumerator;
use sbz_switch::soundcore::{SoundCore, SoundCoreEvent, SoundCoreParamValue};
use sbz_switch::{Configuration, EndpointConfiguration};
use slog::Logger;
use winapi::um::combaseapi::{CoInitializeEx, CoUninitialize};
use winapi::um::objbase::COINIT_APARTMENTTHREADED;

/// Feature and parameter name inside the SoundCore tree.
const FEATURE: &str = "Device Control";
const PARAM: &str = "SelectOutput";

/// Keeps COM initialised for the duration of one operation.
///
/// sbz-switch initialises COM inside every single method and releases it again
/// on return - even when it hands back a COM object that outlives the call.
/// This outer bracket keeps the reference count above zero for a whole
/// operation, so the apartment is not torn down in between.
struct ComGuard {
    owned: bool,
}

impl ComGuard {
    fn new() -> ComGuard {
        // S_OK and S_FALSE (already initialised) both count as success and
        // require a later CoUninitialize. On RPC_E_CHANGED_MODE (negative) it
        // must not be called.
        let hr = unsafe { CoInitializeEx(null_mut(), COINIT_APARTMENTTHREADED) };
        ComGuard { owned: hr >= 0 }
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.owned {
            unsafe { CoUninitialize() };
        }
    }
}

/// Output of the sound card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Output {
    Headphones,
    Speakers,
}

impl Output {
    /// Value the driver expects: 0 = headphones, 1 = speakers.
    pub fn as_u32(self) -> u32 {
        match self {
            Output::Headphones => 0,
            Output::Speakers => 1,
        }
    }

    pub fn from_u32(v: u32) -> Option<Output> {
        match v {
            0 => Some(Output::Headphones),
            1 => Some(Output::Speakers),
            _ => None,
        }
    }

    pub fn toggled(self) -> Output {
        match self {
            Output::Headphones => Output::Speakers,
            Output::Speakers => Output::Headphones,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Output::Headphones => "Headphones",
            Output::Speakers => "Speakers",
        }
    }
}

/// Discards all log output from sbz-switch.
pub fn null_logger() -> Logger {
    Logger::root(slog::Discard, slog::o!())
}

fn os(device: Option<&str>) -> Option<OsString> {
    device.map(OsString::from)
}

fn to_output(value: &SoundCoreParamValue) -> Option<Output> {
    match *value {
        SoundCoreParamValue::U32(v) => Output::from_u32(v),
        SoundCoreParamValue::I32(v) if v >= 0 => Output::from_u32(v as u32),
        _ => None,
    }
}

/// Reads the active output from the driver, targeting just that one value.
///
/// Deliberately not via `sbz_switch::dump`: that reads *every* parameter of
/// *every* feature - on a Sound Blaster Z easily a three-digit number of COM
/// calls for a single value. More importantly, `dump` in 4.1.0 aborts entirely
/// via `?` as soon as any single parameter cannot be read (fixed in the
/// unreleased upstream state, see its CHANGELOG). An unreadable equaliser value
/// would therefore cripple state detection completely. Here only the wanted
/// feature is walked, and unreadable entries are skipped rather than
/// propagated.
pub fn current(device: Option<&str>) -> Result<Output, Box<dyn Error>> {
    let _com = ComGuard::new();
    let logger = null_logger();
    let owned = os(device);

    let enumerator = DeviceEnumerator::with_logger(logger.clone())?;
    let endpoint = match owned.as_deref() {
        Some(id) => enumerator.get_endpoint(id)?,
        None => enumerator.get_default_audio_endpoint()?,
    };

    let clsid = endpoint.clsid()?;
    let id = endpoint.id()?;
    let core = SoundCore::for_device(&clsid, &id, logger)?;

    for feature in core.features(0) {
        let Ok(feature) = feature else { continue };
        if feature.description != FEATURE {
            continue;
        }
        for parameter in feature.parameters() {
            let Ok(parameter) = parameter else { continue };
            if parameter.description != PARAM {
                continue;
            }
            let value = parameter.get()?;
            return to_output(&value)
                .ok_or_else(|| format!("Unexpected SelectOutput value: {:?}", value).into());
        }
    }

    Err(
        "The card does not expose a \"Device Control / SelectOutput\" parameter. \
         Is this really a Sound Blaster Z-series card with the Creative driver installed?"
            .into(),
    )
}

/// Switches the output and optionally sets the volume.
///
/// `volume_percent` in percent (0-100); `None` leaves the volume untouched.
pub fn switch_to(
    device: Option<&str>,
    output: Output,
    volume_percent: Option<u32>,
    mute_during_switch: bool,
) -> Result<(), Box<dyn Error>> {
    let _com = ComGuard::new();
    let logger = null_logger();
    let owned = os(device);
    let id: Option<&OsStr> = owned.as_deref();

    let mut params: IndexMap<String, SoundCoreParamValue> = IndexMap::new();
    params.insert(PARAM.to_string(), SoundCoreParamValue::U32(output.as_u32()));

    let mut creative: IndexMap<String, IndexMap<String, SoundCoreParamValue>> = IndexMap::new();
    creative.insert(FEATURE.to_string(), params);

    let endpoint = volume_percent.map(|v| EndpointConfiguration {
        volume: Some(v.min(100) as f32 / 100.0),
    });

    let configuration = Configuration {
        endpoint,
        creative: Some(creative),
    };

    sbz_switch::set(&logger, id, &configuration, mute_during_switch)
}

/// Blocks and calls `on_change` whenever the output is changed outside of
/// SBSwitch (for example through the Creative control panel).
///
/// Returns when the event stream ends (for example on a driver restart).
pub fn watch_output<F>(device: Option<&str>, mut on_change: F) -> Result<(), Box<dyn Error>>
where
    F: FnMut(Output),
{
    let _com = ComGuard::new();
    let logger = null_logger();
    let owned = os(device);
    let id: Option<&OsStr> = owned.as_deref();

    for event in sbz_switch::watch(&logger, id)? {
        let Ok(SoundCoreEvent::ParamChange { feature, parameter }) = event else {
            continue;
        };
        if feature.description != FEATURE || parameter.description != PARAM {
            continue;
        }
        let Ok(value) = parameter.get() else { continue };
        if let Some(output) = to_output(&value) {
            on_change(output);
        }
    }
    Ok(())
}

/// A playback device: (id, interface, description).
pub type DeviceEntry = (String, String, String);

/// List of all playback devices (for `--list`).
pub fn list_devices() -> Result<Vec<DeviceEntry>, Box<dyn Error>> {
    let _com = ComGuard::new();
    let logger = null_logger();
    Ok(sbz_switch::list_devices(&logger)?
        .into_iter()
        .map(|d| (d.id, d.interface, d.description))
        .collect())
}

/// Automatically looks for a card whose interface name contains
/// "Sound Blaster". That way SBSwitch also works when a different device is set
/// as the Windows default.
pub fn find_sound_blaster() -> Option<String> {
    list_devices()
        .ok()?
        .into_iter()
        .find(|(_, interface, _)| interface.to_lowercase().contains("sound blaster"))
        .map(|(id, _, _)| id)
}
