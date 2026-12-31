use crate::{
    engine::{Mode, Order, Settings},
    gain::{GAINS, GainMode},
    rtl::Tuning,
};

pub const USAGE: &str =
    "airscribe [--live | --simulation] [OPTIONS] [--check SECONDS | --benchmark SECONDS]

No mode       Show the source chooser without opening any radio
--live        Start both RTL-SDRs with both bias tees ON by default
--simulation  Start offline simulation
--check       Run headless and print reception statistics
--benchmark   Run the GUI and print update rates
Timed runs default to simulation unless --live is specified.

Live settings (also prefill the chooser):
--no-bias     Disable both bias tees. Use for externally powered equipment.
--bias        Enable bias power for compatible unpowered loads only
--normal      Assign RTL #0 to 1090 MHz, RTL #1 to 978 MHz
--swap        Assign RTL #1 to 1090 MHz, RTL #0 to 978 MHz
              Default order probes with both bias tees on, otherwise uses #0 on 1090.
--agc         Airscribe adaptive tuner gain (default)
--tuner-agc   Use the RTL-SDR tuner's automatic gain
--no-agc      Manual gain (20.7 dB on 1090ES, 28.0 dB on UAT)
--gain DB     Set manual gain, rounded to the nearest tuner step (0 to 49.6 dB)
--ppm N       Set frequency correction (-50 to 50 ppm, default 0)
Append -1090 or -978 to any bias, AGC, gain or ppm option for one link.
Options are applied in order. Example: --live --agc --gain-978 28 --ppm-1090 -2";

pub struct Options {
    pub mode: Mode,
    pub settings: Settings,
    pub check: bool,
    pub seconds: Option<u32>,
}

pub fn parse(mut args: impl Iterator<Item = String>) -> Result<Options, String> {
    let mut mode = Mode::Off;
    let mut settings = Settings::default();
    let mut check = false;
    let mut seconds = None;
    let mut live_options = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--live" | "--simulation" => {
                if mode != Mode::Off {
                    return Err("Choose one source, --live or --simulation".into());
                }
                mode = if arg == "--live" {
                    Mode::Live
                } else {
                    Mode::Demo
                };
            }
            "--check" | "--benchmark" if seconds.is_none() => {
                check = arg == "--check";
                seconds = Some(
                    args.next()
                        .and_then(|v| v.parse::<u32>().ok())
                        .filter(|&v| v > 0)
                        .ok_or_else(|| format!("{arg} requires a positive number of seconds"))?,
                );
            }
            "--normal" | "--swap" => {
                live_options = true;
                if settings.order != Order::Auto {
                    return Err("Choose one device order".into());
                }
                settings.order = if arg == "--swap" {
                    Order::Swap
                } else {
                    Order::Normal
                };
            }
            _ => {
                live_options = true;
                let (flag, channels): (&str, &mut [Tuning]) =
                    if let Some(flag) = arg.strip_suffix("-1090") {
                        (flag, &mut settings.tuning[..1])
                    } else if let Some(flag) = arg.strip_suffix("-978") {
                        (flag, &mut settings.tuning[1..])
                    } else {
                        (&arg, &mut settings.tuning)
                    };
                let value = if matches!(flag, "--gain" | "--ppm") {
                    args.next()
                } else {
                    None
                };
                for t in channels {
                    match flag {
                        "--bias" | "--no-bias" => t.bias = flag == "--bias",
                        "--agc" => t.mode = GainMode::Adaptive,
                        "--tuner-agc" => t.mode = GainMode::Tuner,
                        "--no-agc" => t.mode = GainMode::Manual,
                        "--gain" => {
                            let db = value
                                .as_ref()
                                .and_then(|s| s.parse::<f64>().ok())
                                .filter(|v| (0.0..=49.6).contains(v))
                                .ok_or_else(|| format!("{arg} requires 0 to 49.6 dB"))?;
                            t.gain = *GAINS
                                .iter()
                                .min_by(|&&a, &&b| {
                                    (a as f64 - db * 10.)
                                        .abs()
                                        .total_cmp(&(b as f64 - db * 10.).abs())
                                })
                                .unwrap();
                            t.mode = GainMode::Manual;
                        }
                        "--ppm" => {
                            t.ppm = value
                                .as_ref()
                                .and_then(|s| s.parse().ok())
                                .filter(|n| (-50..=50).contains(n))
                                .ok_or_else(|| {
                                    format!("{arg} requires an integer from -50 to 50")
                                })?
                        }
                        _ => return Err(format!("Unexpected option {arg}. See --help.")),
                    }
                }
            }
        }
    }
    if seconds.is_some() && mode == Mode::Off {
        mode = Mode::Demo;
    }
    if mode == Mode::Demo && live_options {
        return Err("Radio options require --live or the interactive chooser".into());
    }
    Ok(Options {
        mode,
        settings,
        seconds,
        check,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn options(args: &str) -> Result<Options, String> {
        parse(args.split_whitespace().map(String::from))
    }
    #[test]
    fn shared_defaults_and_safe_startup() {
        let dialog = options("").unwrap();
        let live = options("--live").unwrap();
        assert_eq!(dialog.mode, Mode::Off);
        assert_eq!(dialog.settings.tuning, live.settings.tuning);
        assert!(
            live.settings
                .tuning
                .iter()
                .all(|t| t.bias && t.mode == GainMode::Adaptive)
        );
        for args in ["--simulation", "--check 3", "--benchmark 2"] {
            assert_eq!(options(args).unwrap().mode, Mode::Demo);
        }
        assert_eq!(options("--no-bias").unwrap().mode, Mode::Off);
    }
    #[test]
    fn independent_radio_options() {
        let cfg = options(
            "--live --no-bias --bias-978 --agc --gain-1090 21 --ppm-1090 -4 --tuner-agc-978 --swap",
        )
        .unwrap()
        .settings;
        assert_eq!(cfg.order, Order::Swap);
        assert_eq!(
            cfg.tuning[0],
            Tuning {
                mode: GainMode::Manual,
                gain: 207,
                bias: false,
                ppm: -4
            }
        );
        assert_eq!(cfg.tuning[1].mode, GainMode::Tuner);
        assert!(cfg.tuning[1].bias);
    }
    #[test]
    fn rejects_ambiguous_or_invalid_invocations() {
        for args in [
            "--live --simulation",
            "--live --swap --normal",
            "--simulation --bias",
            "--check 1 --agc",
            "--check 0",
            "--gain NaN",
            "--gain 50",
            "--ppm-978 -51",
            "--live --gain",
            "--no-bias-109",
        ] {
            assert!(options(args).is_err(), "{args}");
        }
    }
}
