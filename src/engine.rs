use crate::{
    decode::*,
    dsp::*,
    gain::{Adaptive, GainMode},
    rtl::{Radio, Tuning},
    sim::Sim,
};
use rustfft::num_complex::Complex32 as C;
use std::{
    collections::VecDeque,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Demo,
    Live,
    Off,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Assignment {
    Auto,
    Single(Band, u32),
    Pair([u32; 2]),
}
impl Assignment {
    pub fn manual_devices(self) -> Option<[Option<u32>; 2]> {
        match self {
            Self::Auto => None,
            Self::Single(Band::Es, id) => Some([Some(id), None]),
            Self::Single(Band::Uat, id) => Some([None, Some(id)]),
            Self::Pair(ids) => Some(ids.map(Some)),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Links {
    Both,
    Only(Band),
}
impl Links {
    // Keep the channel index stable even when UAT is the only stream.
    pub fn indices(self) -> &'static [usize] {
        match self {
            Self::Both => &[0, 1],
            Self::Only(Band::Es) => &[0],
            Self::Only(Band::Uat) => &[1],
        }
    }
}
#[derive(Clone, Copy)]
pub struct Settings {
    pub simulation: Links,
    pub assignment: Assignment,
    pub tuning: [Tuning; 2],
    pub tolerance: u32,
    pub noise: [f32; 2],
    pub attenuation: [f32; 2],
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            simulation: Links::Both,
            assignment: Assignment::Auto,
            tuning: [
                Tuning {
                    gain: 207,
                    ..Tuning::default()
                },
                Tuning::default(),
            ],
            tolerance: 3,
            noise: [1.; 2],
            attenuation: [0.; 2],
        }
    }
}
impl Settings {
    pub fn links(&self, mode: Mode) -> Links {
        match (mode, self.assignment) {
            (Mode::Demo, _) => self.simulation,
            (_, Assignment::Single(band, _)) => Links::Only(band),
            _ => Links::Both,
        }
    }

    fn devices(&self, probe: impl FnOnce() -> bool) -> [Option<u32>; 2] {
        self.assignment.manual_devices().unwrap_or_else(|| {
            if self.tuning.iter().all(|t| t.bias) && probe() {
                [Some(1), Some(0)]
            } else {
                [Some(0), Some(1)]
            }
        })
    }
}

#[derive(Default)]
pub struct Stats {
    pub packets: u64,
    pub candidates: u64,
    pub dropped: u64,
    pub level: f32,
    pub clip: f32,
    pub rate: f32,
    pub device: Option<u32>,
    pub actual: Option<Tuning>,
    pub error: Option<String>,
    gain_request: Option<i32>,
}
pub struct Line {
    pub seconds: f32,
    pub mean: [f32; N],
    pub peak: [f32; N],
    pub histogram: Vec<u16>,
}
#[derive(Default)]
pub struct Feed {
    pub stats: Stats,
    pub lines: VecDeque<Line>,
    pub packets: VecDeque<Packet>,
}
type Shared = Arc<Mutex<Feed>>;
pub struct Engine {
    pub feeds: [Shared; 2],
    pub settings: Arc<Mutex<Settings>>,
    pub mode: Mode,
    pub links: Links,
    stop: Arc<AtomicBool>,
    task: Option<JoinHandle<()>>,
}
impl Engine {
    pub fn start(mode: Mode, config: Settings) -> Self {
        let links = config.links(mode);
        let feeds = [Shared::default(), Shared::default()];
        let stop = Arc::new(AtomicBool::new(false));
        let settings = Arc::new(Mutex::new(config));
        let mut engine = Self {
            feeds: feeds.clone(),
            settings: settings.clone(),
            mode,
            links,
            stop: stop.clone(),
            task: None,
        };
        if mode == Mode::Off {
            return engine;
        }
        engine.task = Some(thread::spawn(move || {
            let devices = if mode == Mode::Live {
                config.devices(|| probe(&stop))
            } else {
                [None; 2]
            };
            if stop.load(Ordering::Relaxed) {
                return;
            }
            thread::scope(|scope| {
                for &i in links.indices() {
                    let feed = feeds[i].clone();
                    let stop = &stop;
                    let settings = &settings;
                    scope.spawn(move || {
                        let mut processor = Processor::new(BANDS[i], &feed);
                        if let Some(index) = devices[i] {
                            feed.lock().unwrap().stats.device = Some(index);
                            if let Err(e) = live(index, i, &mut processor, settings, stop) {
                                let mut f = feed.lock().unwrap();
                                f.stats.error = Some(e);
                                f.stats.actual = None;
                            }
                        } else {
                            let mut sim = Sim::new();
                            let start = Instant::now();
                            let mut deadline = start;
                            let mut samples = vec![C::default(); 65536];
                            while !stop.load(Ordering::Relaxed) {
                                let cfg = *settings.lock().unwrap();
                                sim.noise_scale = cfg.noise[i];
                                sim.amplitude = 10f32.powf(-cfg.attenuation[i] / 20.);
                                sim.fill(BANDS[i], start.elapsed().as_secs_f64(), &mut samples);
                                processor.process(&samples, settings);
                                deadline += Duration::from_secs_f64(
                                    samples.len() as f64 / BANDS[i].rate() as f64,
                                );
                                thread::sleep(deadline.saturating_duration_since(Instant::now()));
                                if deadline.elapsed() > Duration::from_millis(250) {
                                    deadline = Instant::now()
                                }
                            }
                        }
                    });
                }
            });
        }));
        engine
    }
}
impl Drop for Engine {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(task) = self.task.take() {
            let _ = task.join();
        }
    }
}

// On a dual SAWbird, the rejected 1090 MHz path is near the ADC noise floor.
// Fall back to index order if the difference is inconclusive.
fn probe(stop: &AtomicBool) -> bool {
    let measure = |index| -> Result<f64, String> {
        if stop.load(Ordering::Relaxed) {
            return Err("Stopped".into());
        }
        let mut rx = Radio::open(
            index,
            1_090_000_000,
            2_000_000,
            Tuning {
                mode: GainMode::Manual,
                ..Tuning::default()
            },
        )?;
        let mut buf = [0u8; 32768];
        let mut power = 0.;
        for i in 0..12 {
            let n = rx.read(&mut buf)?;
            if i >= 6 {
                power += buf[..n]
                    .iter()
                    .map(|&v| (v as f64 - 127.5).powi(2))
                    .sum::<f64>()
                    / n as f64
            }
        }
        Ok(power / 6.)
    };
    let a = measure(0);
    let b = measure(1);
    eprintln!("1090 MHz path powers (ADC²) {a:?} / {b:?}");
    matches!((a,b),(Ok(a),Ok(b)) if b>4.*a)
}

fn live(
    index: u32,
    i: usize,
    processor: &mut Processor,
    settings: &Mutex<Settings>,
    stop: &AtomicBool,
) -> Result<(), String> {
    let band = BANDS[i];
    let mut tuning = settings.lock().unwrap().tuning[i];
    let mut rx = Radio::open(index, band.mhz() * 1_000_000, band.rate(), tuning)?;
    let feed = processor.feed;
    feed.lock().unwrap().stats.actual = Some(tuning);
    // USB must keep draining even while the DSP or renderer is busy.
    let (tx, queue) = mpsc::sync_channel::<(u64, Vec<u8>)>(8);
    let (recycle, pool) = mpsc::sync_channel(10);
    thread::scope(|scope| {
        scope.spawn(move || {
            let mut samples = Vec::with_capacity(16384);
            let mut next = 0;
            for (sequence, buf) in queue {
                if sequence != next {
                    processor.demod.clear();
                }
                next = sequence + 1;
                convert(&buf, &mut samples);
                let _ = recycle.try_send(buf);
                processor.process(&samples, settings);
            }
        });
        (move || -> Result<(), String> {
            let mut sequence = 0;
            while !stop.load(Ordering::Relaxed) {
                let mut t = settings.lock().unwrap().tuning[i];
                if t.mode == GainMode::Adaptive && tuning.mode == GainMode::Adaptive {
                    // The UI holds the seed gain. Only the DSP can request a new step.
                    t.gain = feed
                        .lock()
                        .unwrap()
                        .stats
                        .gain_request
                        .take()
                        .unwrap_or(tuning.gain);
                }
                if t != tuning {
                    rx.configure(t)?;
                    let mut f = feed.lock().unwrap();
                    f.stats.actual = Some(t);
                    f.stats.gain_request = None;
                    tuning = t;
                }
                let mut buf = pool.try_recv().unwrap_or_else(|_| vec![0u8; 32768]);
                buf.resize(32768, 0);
                let n = rx.read(&mut buf)?;
                buf.truncate(n);
                if tx.try_send((sequence, buf)).is_err() {
                    feed.lock().unwrap().stats.dropped += 1
                }
                sequence += 1;
            }
            Ok(())
        })()
    })
}

struct Processor<'a> {
    band: Band,
    feed: &'a Mutex<Feed>,
    demod: Demod,
    agc: Adaptive,
    previous: Option<Tuning>,
    fft: Spectrum,
    rate_start: Instant,
    received: usize,
    samples: usize,
    clipped: usize,
    power: f32,
}
impl<'a> Processor<'a> {
    fn new(band: Band, feed: &'a Mutex<Feed>) -> Self {
        Self {
            band,
            feed,
            demod: Demod::new(band),
            agc: Adaptive::default(),
            previous: None,
            fft: Spectrum::new(),
            rate_start: Instant::now(),
            received: 0,
            samples: 0,
            clipped: 0,
            power: 0.,
        }
    }
    fn process(&mut self, samples: &[C], settings: &Mutex<Settings>) {
        self.received += samples.len();
        self.samples += samples.len();
        self.power += samples.iter().map(|s| s.norm_sqr()).sum::<f32>();
        self.clipped += samples
            .iter()
            .filter(|s| s.re.abs().max(s.im.abs()) >= 0.996)
            .count();
        if self.band == Band::Uat {
            self.demod.tolerance = settings.lock().unwrap().tolerance
        }
        self.demod.push(samples, |packet| {
            let mut f = self.feed.lock().unwrap();
            f.stats.packets += 1;
            if f.packets.len() == 512 {
                f.packets.pop_front();
            }
            f.packets.push_back(packet);
        });
        self.fft.accumulate(samples);
        if self.samples >= self.band.rate() as usize * 3 / 100 {
            let (mean, peak, histogram) = self.fft.take();
            let mut f = self.feed.lock().unwrap();
            if f.lines.len() == 8 {
                f.lines.pop_front();
            }
            f.lines.push_back(Line {
                mean,
                peak,
                histogram,
                seconds: self.samples as f32 / self.band.rate() as f32,
            });
            f.stats.candidates = self.demod.candidates;
            f.stats.level = 10. * (self.power / self.samples as f32 + 1e-12).log10();
            f.stats.clip = 100. * self.clipped as f32 / self.samples as f32;
            if self.previous != f.stats.actual {
                self.agc.reset();
                self.previous = f.stats.actual;
            }
            if let Some(t) = f.stats.actual
                && t.mode == GainMode::Adaptive
                && f.stats.gain_request.is_none()
            {
                f.stats.gain_request = self.agc.observe(t.gain, f.stats.level, f.stats.clip);
            }
            if self.rate_start.elapsed().as_secs_f32() >= 1. {
                f.stats.rate = self.received as f32 / self.rate_start.elapsed().as_secs_f32() / 1e6;
                self.received = 0;
                self.rate_start = Instant::now();
            }
            self.power = 0.;
            self.clipped = 0;
            self.samples = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_radio_never_probes_or_opens_a_second_path() {
        let mut config = Settings {
            assignment: Assignment::Single(Band::Uat, 0),
            ..Settings::default()
        };
        let no_probe = || panic!("unexpected radio probe");
        assert_eq!(config.devices(no_probe), [None, Some(0)]);
        config.assignment = Assignment::Single(Band::Es, 3);
        assert_eq!(config.devices(no_probe), [Some(3), None]);
        config.assignment = Assignment::Auto;
        assert_eq!(config.devices(|| true), [Some(1), Some(0)]);
        config.tuning[1].bias = false;
        assert_eq!(config.devices(no_probe), [Some(0), Some(1)]);
        config.assignment = Assignment::Pair([3, 2]);
        assert_eq!(config.devices(no_probe), [Some(3), Some(2)]);
    }
}
