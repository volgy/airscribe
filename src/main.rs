mod cli;
mod decode;
mod dsp;
mod engine;
mod fec;
mod gain;
mod rtl;
mod sim;
mod traffic;
mod ui;

use engine::*;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
static INTERRUPTED: AtomicBool = AtomicBool::new(false);
fn interrupted() -> bool {
    INTERRUPTED.load(Ordering::Relaxed)
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("{msg}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.iter().any(|a| matches!(a.as_str(), "-h" | "--help")) {
        println!("{}", cli::USAGE);
        return Ok(());
    }
    let cli::Options {
        mode,
        settings,
        seconds,
        check,
    } = cli::parse(args.into_iter())?;
    if mode == Mode::Live {
        for &i in settings.links(mode).indices() {
            let band = decode::BANDS[i];
            let t = settings.tuning[i];
            eprintln!(
                "{} MHz  bias {}  {:?} gain  {} ppm",
                band.mhz(),
                if t.bias { "ON" } else { "off" },
                t.mode,
                t.ppm
            );
        }
    }
    // Give the radio owners time to disable bias on terminal interrupts.
    ctrlc::set_handler(|| INTERRUPTED.store(true, Ordering::Relaxed)).map_err(|e| e.to_string())?;
    if check {
        let rx = Engine::start(mode, settings);
        let end =
            std::time::Instant::now() + std::time::Duration::from_secs(seconds.unwrap().into());
        while !interrupted() && std::time::Instant::now() < end {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let mut failed = false;
        for &i in settings.links(mode).indices() {
            let band = decode::BANDS[i];
            let f = rx.feeds[i].lock().unwrap();
            let s = &f.stats;
            let source = match (mode, s.device) {
                (Mode::Demo, _) => "simulation".to_string(),
                (_, Some(id)) => format!("RTL #{id}"),
                _ => "starting".to_string(),
            };
            println!(
                "{} MHz  {source}  {:.3} MS/s  {:.1} dBFS  {:.4}% clipped  {} drops  {} candidates  {} valid",
                band.mhz(),
                s.rate,
                s.level,
                s.clip,
                s.dropped,
                s.candidates,
                s.packets
            );
            if let Some(t) = s.actual {
                println!(
                    "  {}   {} ppm   bias {}",
                    t.gain_label(),
                    t.ppm,
                    if t.bias { "on" } else { "off" }
                );
            }
            if let Some(e) = &s.error {
                eprintln!("{e}");
                failed = true;
            } else if f.lines.is_empty() {
                eprintln!("No sample blocks received");
                failed = true;
            }
        }
        if failed {
            return Err("Check receiver access and startup time".into());
        }
        return Ok(());
    }
    ui::run(mode, settings, seconds.map(|v| v as f32)).map_err(|e| e.to_string())
}
