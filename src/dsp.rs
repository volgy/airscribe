use crate::{decode::*, fec::Code};
use rustfft::{Fft, FftPlanner, num_complex::Complex32 as C};
use std::{
    sync::Arc,
    time::{Instant, SystemTime, UNIX_EPOCH},
};

pub const N: usize = 512;
pub const LEVELS: usize = 112;
pub const SYNC: u64 = 0xEACDDA4E2;
const MASK: u64 = (1 << 36) - 1;
const UPLINK: usize = 36 * 2 + 552 * 16;
pub fn utc() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

pub struct Demod {
    band: Band,
    carry: Vec<C>,
    code: Code,
    pub candidates: u64,
    pub tolerance: u32,
}
impl Demod {
    pub fn new(band: Band) -> Self {
        Self {
            band,
            carry: Vec::new(),
            code: Code::new(),
            candidates: 0,
            tolerance: 3,
        }
    }
    pub fn clear(&mut self) {
        self.carry.clear()
    }
    pub fn push(&mut self, samples: &[C], mut send: impl FnMut(Packet)) {
        self.carry.extend_from_slice(samples);
        let keep = match self.band {
            Band::Es => 239,
            Band::Uat => UPLINK - 1,
        };
        if self.carry.len() <= keep {
            return;
        }
        let end = self.carry.len() - keep;
        let data = &self.carry;
        match self.band {
            Band::Es => {
                let mut i = 0;
                while i < end {
                    let w = &data[i..i + 240];
                    i += 1;
                    // Four half-microsecond pulses at 0, 1, 3.5 and 4.5 us.
                    if w[0].norm_sqr() <= w[1].norm_sqr()
                        || w[2].norm_sqr() <= w[3].norm_sqr()
                        || w[7].norm_sqr() <= w[6].norm_sqr()
                        || w[9].norm_sqr() <= w[8].norm_sqr()
                    {
                        continue;
                    }
                    let high = [0, 2, 7, 9].map(|j| w[j].norm_sqr()).iter().sum::<f32>();
                    let low = [4, 5, 11, 12, 13, 14]
                        .map(|j| w[j].norm_sqr())
                        .iter()
                        .sum::<f32>();
                    if high < low * 2. || high < 0.004 {
                        continue;
                    }
                    let mut d = [0u8; 14];
                    for (k, pair) in w[16..].as_chunks::<2>().0.iter().enumerate() {
                        d[k / 8] =
                            (d[k / 8] << 1) | (pair[0].norm_sqr() > pair[1].norm_sqr()) as u8;
                        if k == 4 && !matches!(d[0], 17 | 18) {
                            break;
                        }
                    }
                    if !matches!(d[0] >> 3, 17 | 18) {
                        continue;
                    }
                    self.candidates += 1;
                    if crc(&d) != 0 {
                        continue;
                    }
                    send(packet(self.band, w, d.to_vec(), d.to_vec(), 0, 0.));
                    i += 239;
                }
            }
            Band::Uat => {
                // Test both half-symbol phases, retaining enough lookahead for a ground uplink.
                let mut shifts = [0u64; 2];
                let mut skip = 0;
                for i in 0..end + 70 {
                    let reg = &mut shifts[i % 2];
                    let cross = data[i].re * data[i + 1].im - data[i].im * data[i + 1].re;
                    *reg = ((*reg << 1) | u64::from(cross > 0.)) & MASK;
                    if i < 70 + skip {
                        continue;
                    }
                    let errors = (*reg ^ SYNC).count_ones();
                    if errors.min(36 - errors) > self.tolerance {
                        continue;
                    }
                    self.candidates += 1;
                    let start = i - 70;
                    let up = errors > 18;
                    let w = &data[start..start + if up { UPLINK } else { 840 }];
                    let mut raw = vec![0u8; if up { 552 } else { 48 }];
                    let mut zero = 0.;
                    let mut one = 0.;
                    let pattern = if up { SYNC ^ MASK } else { SYNC };
                    for (j, p) in w[..72].as_chunks::<2>().0.iter().enumerate() {
                        if pattern >> (35 - j) & 1 == 1 {
                            one += phase(p)
                        } else {
                            zero += phase(p)
                        }
                    }
                    let count = pattern.count_ones() as f32;
                    let threshold = (one / count + zero / (36. - count)) * 0.5;
                    for (byte, chunk) in raw.iter_mut().zip(w[72..].as_chunks::<16>().0) {
                        for pair in chunk.as_chunks::<2>().0 {
                            *byte = (*byte << 1) | u8::from(phase(pair) > threshold)
                        }
                    }
                    if let Some((bytes, fixes)) = correct(&self.code, &raw, up) {
                        if bytes.len() == 18 {
                            raw.truncate(30)
                        }
                        let len = 72 + raw.len() * 16;
                        send(packet(self.band, &w[..len], bytes, raw, fixes, threshold));
                        skip = start + len;
                    }
                }
            }
        }
        self.carry.drain(..end);
    }
}
fn phase(p: &[C]) -> f32 {
    (p[0].conj() * p[1]).arg()
}

pub fn correct(code: &Code, raw: &[u8], up: bool) -> Option<(Vec<u8>, usize)> {
    if up {
        let mut data = Vec::with_capacity(432);
        let mut fixes = 0;
        for i in 0..6 {
            let mut block: Vec<_> = raw[i..].iter().step_by(6).copied().collect();
            fixes += code.repair(&mut block, 20)?;
            data.extend_from_slice(&block[..72]);
        }
        return Some((data, fixes));
    }
    for (size, k) in [(48, 14), (30, 12)] {
        let mut d = raw[..size].to_vec();
        if let Some(n) = code.repair(&mut d, k)
            && (d[0] >> 3 == 0) == (size == 30)
        {
            d.truncate(size - k);
            return Some((d, n));
        }
    }
    None
}

fn packet(
    band: Band,
    w: &[C],
    bytes: Vec<u8>,
    raw: Vec<u8>,
    fixes: usize,
    threshold: f32,
) -> Packet {
    let (report, scope) = match band {
        Band::Es => (Report::es(&bytes), w.iter().map(|s| s.norm()).collect()),
        Band::Uat => (
            Report::uat(&bytes),
            w.as_chunks::<2>().0.iter().map(|p| phase(p)).collect(),
        ),
    };
    Packet {
        at: Instant::now(),
        utc: utc(),
        iq: w.into(),
        threshold,
        band,
        report,
        scope,
        bytes,
        raw,
        fixes,
        level: 10. * (w.iter().map(|s| s.norm_sqr()).sum::<f32>() / w.len() as f32).log10(),
    }
}

pub struct Spectrum {
    fft: Arc<dyn Fft<f32>>,
    window: [f32; N],
    scratch: Vec<C>,
    mean: [f32; N],
    peak: [f32; N],
    histogram: Vec<u16>,
    count: usize,
}
impl Spectrum {
    pub fn new() -> Self {
        let fft = FftPlanner::new().plan_fft_forward(N);
        let scratch = vec![C::default(); fft.get_inplace_scratch_len()];
        let window = std::array::from_fn(|i| {
            (1. - (std::f32::consts::TAU * i as f32 / N as f32).cos()) / N as f32
        });
        Self {
            fft,
            scratch,
            window,
            mean: [0.; N],
            peak: [0.; N],
            count: 0,
            histogram: vec![0; N * LEVELS],
        }
    }
    pub fn accumulate(&mut self, samples: &[C]) {
        for chunk in samples.as_chunks::<N>().0 {
            let mut buf: [C; N] = std::array::from_fn(|i| chunk[i] * self.window[i]);
            self.fft.process_with_scratch(&mut buf, &mut self.scratch);
            for (i, s) in buf.iter().enumerate() {
                let j = (i + N / 2) % N;
                let p = s.norm_sqr();
                // One dB per row. A histogram retains short bursts that averaging hides.
                let row = ((-10. * (p + 1e-12).log10()) as usize).min(LEVELS - 1);
                self.histogram[row * N + j] += 1;
                self.mean[j] += p;
                self.peak[j] = self.peak[j].max(p);
            }
            self.count += 1;
        }
    }
    pub fn take(&mut self) -> ([f32; N], [f32; N], Vec<u16>) {
        let n = self.count.max(1) as f32;
        let mean = self.mean.map(|p| 10. * (p / n + 1e-12).log10());
        let peak = self.peak.map(|p| 10. * (p + 1e-12).log10());
        self.mean.fill(0.);
        self.peak.fill(0.);
        self.count = 0;
        (
            mean,
            peak,
            std::mem::replace(&mut self.histogram, vec![0; N * LEVELS]),
        )
    }
}
pub fn convert(buf: &[u8], out: &mut Vec<C>) {
    out.clear();
    out.extend(
        buf.as_chunks::<2>()
            .0
            .iter()
            .map(|p| C::new(p[0] as f32 - 127.5, p[1] as f32 - 127.5) / 128.),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        sim::{Sim, modulate},
        traffic::Traffic,
    };
    #[test]
    fn both_modulations_across_usb_boundaries() {
        for band in BANDS {
            let mut sim = Sim::new();
            let mut demod = Demod::new(band);
            let mut traffic = Traffic::default();
            let mut samples = vec![C::default(); 16384];
            for i in 0..40 {
                sim.fill(band, i as f64 / 32., &mut samples);
                for part in samples.chunks(757) {
                    demod.push(part, |p| traffic.push(p));
                }
            }
            demod.push(&vec![C::default(); UPLINK], |p| traffic.push(p));
            assert_eq!(traffic.total, 40);
            assert_eq!(traffic.tracks.len(), if band == Band::Es { 8 } else { 4 });
            for t in traffic.tracks.values() {
                assert!(t.data.pos.is_some() && t.data.speed.is_some() && !t.data.call.is_empty());
            }
        }
    }
    #[test]
    fn uplink_deinterleaving_and_correction() {
        let code = Code::new();
        let mut raw = vec![0u8; 552];
        let mut data = vec![];
        for j in 0..6 {
            let block = vec![j as u8; 72];
            data.extend_from_slice(&block);
            for (k, b) in code.encode(&block, 20).into_iter().enumerate() {
                raw[6 * k + j] = b;
            }
        }
        raw[20] ^= 11;
        let mut iq = vec![C::default(); UPLINK + 50];
        modulate(&raw, SYNC ^ MASK, &mut iq[7..], 0.6);
        let mut packets = vec![];
        Demod::new(Band::Uat).push(&iq, |p| packets.push(p));
        assert_eq!(packets.len(), 1);
        assert_eq!(packets[0].bytes, data);
        assert_eq!(packets[0].fixes, 1);
        assert!(packets[0].report.id.is_none());
    }
    #[test]
    fn corrected_basic_uat_and_uncorrectable_frame() {
        let payload = [
            0x00, 0xa6, 0x6e, 0xf1, 0x35, 0x44, 0x5d, 0x52, 0x5a, 0x0c, 0x05, 0x19, 0x11, 0x90,
            0x21, 0x20, 0x48, 0x00,
        ];
        let code = Code::new();
        let mut received = code.encode(&payload, 12);
        received.resize(48, 0x77);
        received[0] ^= 0xff;
        let (data, count) = correct(&code, &received, false).unwrap();
        assert_eq!(count, 1);
        assert_eq!(data, payload);
        let r = Report::uat(&data);
        assert_eq!(r.altitude, Some(1000));
        assert_eq!(r.id, Some(0xa66ef1));
        for v in &mut received[1..7] {
            *v ^= 0x77;
        }
        assert!(correct(&code, &received, false).is_none());
    }
    #[test]
    fn fft_frequency_and_coherent_gain() {
        let mut fft = Spectrum::new();
        let tone: Vec<_> = (0..N)
            .map(|k| C::from_polar(0.5, std::f32::consts::TAU * 31. * k as f32 / N as f32))
            .collect();
        fft.accumulate(&tone);
        let (mean, _, hist) = fft.take();
        assert_eq!(hist.iter().map(|&x| x as usize).sum::<usize>(), N);
        let (bin, db) = mean
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .unwrap();
        assert_eq!(bin, N / 2 + 31);
        assert!((db + 6.0206).abs() < 0.01);
    }
}
