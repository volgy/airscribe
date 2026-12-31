mod decode;
mod dsp;
mod engine;
mod fec;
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

const USAGE: &str =
    "airscribe [--live [--bias] [--normal | --swap]] [--check SECONDS | --benchmark SECONDS]

Default       Receive simulated I/Q without opening USB devices
--live        Receive both RTL-SDR channels
--bias        Enable both bias tees for the unpowered dual SAWbird
--normal      Assign RTL #0 to 1090 MHz and RTL #1 to 978 MHz
--swap        Assign RTL #1 to 1090 MHz and RTL #0 to 978 MHz
--check       Run headless and print reception statistics
--benchmark   Show the GUI and print update rates for a limited time";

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
    let mut args = std::env::args().skip(1);
    let mut mode = Mode::Demo;
    let mut settings = Settings::default();
    let mut check = false;
    let mut seconds = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--help" | "-h" => {
                println!("{USAGE}");
                return Ok(());
            }
            "--live" => mode = Mode::Live,
            "--bias" => {
                for t in &mut settings.tuning {
                    t.bias = true
                }
            }
            "--swap" if settings.order == Order::Auto => settings.order = Order::Swap,
            "--normal" if settings.order == Order::Auto => settings.order = Order::Normal,
            "--check" | "--benchmark" if seconds.is_none() => {
                check = arg == "--check";
                let n = args
                    .next()
                    .and_then(|v| v.parse::<u32>().ok())
                    .filter(|&v| v > 0)
                    .ok_or(USAGE)?;
                seconds = Some(n);
            }
            _ => return Err(USAGE.into()),
        }
    }
    if mode == Mode::Demo && (settings.tuning[0].bias || settings.order != Order::Auto) {
        return Err(USAGE.into());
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
        for (band, feed) in decode::BANDS.into_iter().zip(&rx.feeds) {
            let f = feed.lock().unwrap();
            let s = &f.stats;
            println!(
                "{} MHz  {:?}  {:.3} MS/s  {:.1} dBFS  {:.4}% clipped  {} drops  {} candidates  {} valid",
                band.mhz(),
                s.device,
                s.rate,
                s.level,
                s.clip,
                s.dropped,
                s.candidates,
                s.packets
            );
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
