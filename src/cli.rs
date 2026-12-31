use crate::{
    decode::Band,
    engine::{Assignment, Links, Mode, Settings},
    gain::{GAINS, GainMode},
    rtl::Tuning,
};

pub const USAGE: &str = "airscribe [--live | --simulation] [--both | --1090 | --978] [OPTIONS]
          [--check SECONDS | --benchmark SECONDS]

No mode       Detect RTL-SDRs and show the chooser without opening a radio
--live        Start live reception with bias power ON by default
--simulation  Start offline simulation
--both        Receive both links concurrently (default, two RTL-SDRs for live)
--1090        Receive 1090ES only (one RTL-SDR for live)
--978         Receive UAT only (one RTL-SDR for live)
--check       Run headless and print reception statistics
--benchmark   Run the GUI and print update rates
Timed runs default to simulation unless --live is specified.

Live settings (also prefill the chooser):
--device N    RTL-SDR index for --1090 or --978 (default 0, no probe)
--no-bias     Disable bias power for passive antennas or external power
--bias        Enable bias power for compatible unpowered loads only
--normal      Assign RTL #0 to 1090 MHz, RTL #1 to 978 MHz
--swap        Assign RTL #1 to 1090 MHz, RTL #0 to 978 MHz
              Dual only. Auto probes with both bias tees on, else uses #0 on 1090.
              The probe requires band-specific filters (e.g. a dual SAWbird).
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
    let mut links = None;
    let mut device = None;
    let mut targeted = [false; 2];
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
            "--both" | "--1090" | "--978" => {
                if links.is_some() {
                    return Err("Choose one of --both, --1090 or --978".into());
                }
                links = Some(match arg.as_str() {
                    "--1090" => Links::Only(Band::Es),
                    "--978" => Links::Only(Band::Uat),
                    _ => Links::Both,
                });
            }
            "--device" => {
                live_options = true;
                if device.is_some() {
                    return Err("Choose one RTL-SDR index".into());
                }
                device = Some(
                    args.next()
                        .and_then(|v| v.parse::<u32>().ok())
                        .ok_or("--device requires a non-negative RTL-SDR index")?,
                );
            }
            "--normal" | "--swap" => {
                live_options = true;
                if settings.assignment != Assignment::Auto {
                    return Err("Choose one device order".into());
                }
                settings.assignment =
                    Assignment::Pair(if arg == "--swap" { [1, 0] } else { [0, 1] });
            }
            _ => {
                live_options = true;
                let (flag, channels): (&str, &mut [Tuning]) =
                    if let Some(flag) = arg.strip_suffix("-1090") {
                        targeted[0] = true;
                        (flag, &mut settings.tuning[..1])
                    } else if let Some(flag) = arg.strip_suffix("-978") {
                        targeted[1] = true;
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
    let links = links.unwrap_or(Links::Both);
    for (i, used) in targeted.into_iter().enumerate() {
        if used && !links.indices().contains(&i) {
            return Err(format!(
                "Radio option targets the disabled {} MHz link",
                crate::decode::BANDS[i].mhz()
            ));
        }
    }
    if device.is_some() && links == Links::Both {
        return Err("--device requires --1090 or --978".into());
    }
    if links != Links::Both && settings.assignment != Assignment::Auto {
        return Err("--normal and --swap require both links. Use --device N for one link.".into());
    }
    if seconds.is_some() && mode == Mode::Off {
        mode = Mode::Demo;
    }
    if mode == Mode::Demo && live_options {
        return Err("Radio options require --live or the interactive chooser".into());
    }
    if mode != Mode::Live {
        settings.simulation = links;
    }
    if mode != Mode::Demo
        && let Links::Only(band) = links
    {
        settings.assignment = Assignment::Single(band, device.unwrap_or(0));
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
        assert_eq!(dialog.settings.links(dialog.mode), Links::Both);
        assert_eq!(live.settings.links(live.mode), Links::Both);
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
    fn single_link_for_live_chooser_and_simulation() {
        for (flag, band) in [("--1090", Band::Es), ("--978", Band::Uat)] {
            for prefix in ["", "--simulation", "--live", "--check 3", "--benchmark 2"] {
                let opts = options(&format!("{prefix} {flag}")).unwrap();
                assert_eq!(opts.settings.links(opts.mode), Links::Only(band));
                if opts.mode == Mode::Demo {
                    assert_eq!(opts.settings.assignment, Assignment::Auto);
                } else {
                    assert_eq!(opts.settings.assignment, Assignment::Single(band, 0));
                }
            }
        }
        let cfg = options("--device 1 --live --no-bias --978 --gain-978 28")
            .unwrap()
            .settings;
        assert_eq!(cfg.assignment, Assignment::Single(Band::Uat, 1));
        assert!(!cfg.tuning[1].bias);
        assert_eq!(cfg.tuning[1].mode, GainMode::Manual);
    }
    #[test]
    fn independent_radio_options() {
        let cfg = options(
            "--live --no-bias --bias-978 --agc --gain-1090 21 --ppm-1090 -4 --tuner-agc-978 --swap",
        )
        .unwrap()
        .settings;
        assert_eq!(cfg.assignment, Assignment::Pair([1, 0]));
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
            "--1090 --978",
            "--both --978",
            "--978 --swap",
            "--normal --1090",
            "--live --no-bias-1090 --978",
            "--1090 --gain-978 20",
            "--device 0",
            "--1090 --device -1",
            "--978 --device 0 --device 1",
            "--978 --simulation --device 0",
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
