//! One librtlsdr handle per acquisition thread. Load at runtime so the
//! simulator also works on machines without SDR software.
use crate::gain::GainMode;
use libloading::Library;
use std::ffi::c_void;

type Dev = *mut c_void;
type Set = unsafe extern "C" fn(Dev, i32) -> i32;
type Tune = unsafe extern "C" fn(Dev, u32) -> i32;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tuning {
    pub mode: GainMode,
    pub gain: i32, // tenths of dB
    pub ppm: i32,
    pub bias: bool,
}
impl Tuning {
    pub fn gain_label(self) -> String {
        match self.mode {
            GainMode::Tuner => "Tuner AGC".to_owned(),
            _ => format!("{:?} {:.1} dB", self.mode, self.gain as f32 / 10.),
        }
    }
}
impl Default for Tuning {
    fn default() -> Self {
        Self {
            mode: GainMode::Adaptive,
            gain: 280,
            ppm: 0,
            bias: true,
        }
    }
}

pub struct Radio {
    dev: Dev,
    close: unsafe extern "C" fn(Dev) -> i32,
    set_bias: Set,
    set_gain_mode: Set,
    set_gain: Set,
    set_ppm: Set,
    read: unsafe extern "C" fn(Dev, *mut c_void, i32, *mut i32) -> i32,
    tuning: Option<Tuning>,
    _lib: Library,
}

fn check(operation: &str, code: i32) -> Result<(), String> {
    if code == 0 {
        Ok(())
    } else {
        Err(format!("{operation} failed ({code})"))
    }
}

fn library() -> Result<Library, String> {
    #[cfg(target_os = "macos")]
    let names = [
        "/opt/homebrew/lib/librtlsdr.dylib",
        "/usr/local/lib/librtlsdr.dylib",
        "librtlsdr.dylib",
    ];
    #[cfg(target_os = "windows")]
    let names = ["rtlsdr.dll"];
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let names = ["librtlsdr.so.0", "librtlsdr.so"];
    // SAFETY: load the platform's librtlsdr. Keep it alive for all symbol calls.
    names
        .iter()
        .find_map(|name| unsafe { Library::new(name) }.ok())
        .ok_or_else(|| "Cannot load librtlsdr".to_owned())
}

/// Enumerate USB descriptors only. Opening a radio and probing the RF paths
/// are separate live operations. A detected radio may still be busy.
pub fn device_count() -> Result<u32, String> {
    let lib = library()?;
    // SAFETY: signature from rtl-sdr.h. The library outlives the call.
    unsafe {
        let count = lib
            .get::<unsafe extern "C" fn() -> u32>(b"rtlsdr_get_device_count")
            .map_err(|_| "Missing RTL-SDR enumeration support")?;
        Ok(count())
    }
}

impl Radio {
    pub fn open(index: u32, frequency: u32, rate: u32, tuning: Tuning) -> Result<Self, String> {
        let lib = library()?;
        // SAFETY: signatures match rtl-sdr.h. Resolve everything before opening,
        // keep the library loaded through Drop, and never share device pointers.
        unsafe {
            macro_rules! sym {
                ($name:literal, $ty:ty) => {
                    *lib.get::<$ty>(concat!("rtlsdr_", $name).as_bytes())
                        .map_err(|e| e.to_string())?
                };
            }
            let open = sym!("open", unsafe extern "C" fn(*mut Dev, u32) -> i32);
            let rate_fn = sym!("set_sample_rate", Tune);
            let center = sym!("set_center_freq", Tune);
            let reset = sym!("reset_buffer", unsafe extern "C" fn(Dev) -> i32);
            let mut rx = Self {
                dev: std::ptr::null_mut(),
                close: sym!("close", unsafe extern "C" fn(Dev) -> i32),
                set_bias: sym!("set_bias_tee", Set),
                set_gain_mode: sym!("set_tuner_gain_mode", Set),
                set_gain: sym!("set_tuner_gain", Set),
                set_ppm: sym!("set_freq_correction", Set),
                read: sym!(
                    "read_sync",
                    unsafe extern "C" fn(Dev, *mut c_void, i32, *mut i32) -> i32
                ),
                tuning: None,
                _lib: lib,
            };
            let mut dev = std::ptr::null_mut();
            check(&format!("Open RTL #{index}"), open(&mut dev, index))?;
            rx.dev = dev;
            check("Center frequency", center(dev, frequency))?;
            check("Sample rate", rate_fn(dev, rate))?;
            rx.configure(tuning)?;
            check("Reset buffer", reset(dev))?;
            Ok(rx)
        }
    }

    pub fn configure(&mut self, t: Tuning) -> Result<(), String> {
        let old = self.tuning;
        // SAFETY: all operations are on this thread's open device.
        unsafe {
            if old.map(|o| o.bias) != Some(t.bias) {
                check("Bias tee", (self.set_bias)(self.dev, t.bias.into()))?;
            }
            // Tuner AGC is separate from the RTL2832 digital AGC.
            let manual = t.mode != GainMode::Tuner;
            let mode_changed = old.map(|o| o.mode != GainMode::Tuner) != Some(manual);
            if mode_changed {
                check(
                    "Tuner gain mode",
                    (self.set_gain_mode)(self.dev, manual.into()),
                )?;
            }
            if manual && (mode_changed || old.map(|o| o.gain) != Some(t.gain)) {
                check("Gain", (self.set_gain)(self.dev, t.gain))?;
            }
            if old.unwrap_or_default().ppm != t.ppm {
                check("Correction", (self.set_ppm)(self.dev, t.ppm))?;
            }
        }
        self.tuning = Some(t);
        Ok(())
    }

    pub fn read(&mut self, data: &mut [u8]) -> Result<usize, String> {
        let mut count = 0;
        // SAFETY: data remains exclusively borrowed throughout the synchronous read.
        check("USB read", unsafe {
            (self.read)(
                self.dev,
                data.as_mut_ptr().cast(),
                data.len() as i32,
                &mut count,
            )
        })?;
        if count <= 0 || count % 2 != 0 {
            return Err(format!("Invalid USB read ({count} bytes)"));
        }
        Ok(count as usize)
    }
}

impl Drop for Radio {
    fn drop(&mut self) {
        if !self.dev.is_null() {
            // SAFETY: sole owner. Power down before releasing the handle.
            unsafe {
                if (self.set_bias)(self.dev, 0) != 0 {
                    eprintln!("Warning: failed to disable bias tee")
                }
                (self.close)(self.dev);
            }
        }
    }
}
