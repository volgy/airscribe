//! Local-only source. These complex samples never leave the receive pipeline.
use crate::{decode::*, dsp::SYNC, fec::Code};
use rustfft::num_complex::Complex32 as C;

fn put(d: &mut [u8], start: usize, n: usize, value: u32) {
    for i in 0..n {
        let k = start + i;
        d[k / 8] |= (((value >> (n - 1 - i)) & 1) as u8) << (7 - k % 8);
    }
}
pub const HOME: Point = [36.1245, -86.6782];
const PLANES: [(&str, f64, f64, i32, i32, i32); 12] = [
    ("DAL1824", -17., 12., 12800, 317, 64),
    ("SWA725", 29., 26., 27800, 411, 211),
    ("UAL328", -49., -17., 35200, 468, 128),
    ("AAL651", 51., -7., 31000, 442, 18),
    ("FFT410", -32., 31., 21800, 380, 95),
    ("JIA5172", 14., -23., 8700, 251, 328),
    ("N214DX", -5., -11., 3800, 143, 249),
    ("FDX38", 66., 17., 34200, 482, 278),
    ("N81KT", 17., 10., 5500, 155, 112),
    ("N703PM", -37., -2., 2600, 122, 319),
    ("N45JC", -11., -31., 4400, 165, 31),
    ("N103AH", 41., -26., 7500, 177, 240),
];

pub struct Sim {
    rng: u32,
    tick: usize,
    code: Code,
    noise: C,
    pub noise_scale: f32,
    pub amplitude: f32,
}
impl Sim {
    pub fn new() -> Self {
        Self {
            rng: 2134321,
            tick: 0,
            code: Code::new(),
            noise: C::default(),
            noise_scale: 1.,
            amplitude: 1.,
        }
    }
    fn rand(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng as i32) as f32 / 2147483648.
    }

    pub fn fill(&mut self, band: Band, time: f64, out: &mut [C]) {
        for s in out.iter_mut() {
            let noise = C::new(self.rand() + self.rand(), self.rand() + self.rand())
                * (0.027 * self.noise_scale);
            *s = noise + self.noise * 0.78;
            self.noise = noise;
        }
        let es = band == Band::Es;
        let i = self.tick % if es { 8 } else { 4 } + if es { 0 } else { 8 };
        let phase = self.tick / 8 % 4;
        self.tick += 1;
        let (call, x, y, alt, speed, heading) = PLANES[i];
        let angle = (heading as f64).to_radians();
        let e = (angle.sin() * speed as f64).round() as i32;
        let n = (angle.cos() * speed as f64).round() as i32;
        let lat = HOME[0] + ((y + time * n as f64 / 3600. + 40.).rem_euclid(80.) - 40.) / 60.;
        let lon = HOME[1]
            + ((x + time * e as f64 / 3600. + 75.).rem_euclid(150.) - 75.)
                / (60. * HOME[0].to_radians().cos());
        let mut d = vec![0u8; if es { 14 } else { 34 }];
        d[0] = if es { 0x8d } else { 8 };
        put(&mut d, 8, 24, 0xa30c52 + 0x1713 * i as u32);
        let name = format!("{call:<8}");
        let strength = self.amplitude * (0.57 + 0.24 * self.rand());
        let start = 100 + (self.rng as usize % (out.len() - 1100));
        let w = &mut out[start..];
        if es {
            match phase {
                0 => {
                    d[4] = 0x20;
                    for (i, c) in name.bytes().enumerate() {
                        put(&mut d, 40 + i * 6, 6, (c & 63) as u32)
                    }
                }
                2 => {
                    d[4] = 0x99;
                    put(&mut d, 45, 1, (e < 0) as u32);
                    put(&mut d, 46, 10, e.unsigned_abs() + 1);
                    put(&mut d, 56, 1, (n < 0) as u32);
                    put(&mut d, 57, 10, n.unsigned_abs() + 1);
                    put(&mut d, 69, 9, 1);
                }
                _ => {
                    let odd = (phase == 3) as u32;
                    d[4] = 11 << 3;
                    let v = (alt as u32 + 1000) / 25;
                    put(&mut d, 40, 12, ((v & !15) << 1) | 16 | (v & 15));
                    put(&mut d, 53, 1, odd);
                    for (offset, value, span) in [(54, lat, 60), (71, lon, zones(lat) as u32)] {
                        put(
                            &mut d,
                            offset,
                            17,
                            ((value * (span - odd) as f64 / 360.).rem_euclid(1.) * 131072.).round()
                                as u32,
                        );
                    }
                }
            }
            let check = crc(&d[..11]);
            put(&mut d, 88, 24, check);
            let carrier = C::from_polar(strength, 0.55 + i as f32 * 0.23);
            for j in [0, 2, 7, 9] {
                w[j] += carrier
            }
            for j in 0..112 {
                w[16 + 2 * j + 1 - bits(&d, j, 1) as usize] += carrier
            }
        } else {
            put(
                &mut d,
                32,
                23,
                (lat * 16777216. / 360.).round() as i32 as u32,
            );
            put(
                &mut d,
                55,
                24,
                (lon * 16777216. / 360.).round() as i32 as u32,
            );
            put(&mut d, 80, 12, ((alt + 1025) / 25) as u32);
            put(&mut d, 92, 4, 9);
            for (offset, v) in [(99, n), (110, e)] {
                put(&mut d, offset, 1, (v < 0) as u32);
                put(&mut d, offset + 1, 10, v.unsigned_abs() + 1);
            }
            for (i, part) in format!("0{name}").as_bytes().chunks(3).enumerate() {
                let value = part.iter().fold(0, |v, c| {
                    v * 40 + BASE40.iter().position(|b| b == c).unwrap() as u32
                });
                put(&mut d, 136 + i * 16, 16, value);
            }
            put(&mut d, 214, 1, 1);
            let mut word = self.code.encode(&d, 14);
            if self.tick.is_multiple_of(7) {
                word[16] ^= 3;
            }
            modulate(&word, SYNC, w, strength);
        }
        for sample in out {
            sample.re = sample.re.clamp(-0.99609375, 0.99609375);
            sample.im = sample.im.clamp(-0.99609375, 0.99609375);
        }
    }
}

pub fn modulate(word: &[u8], sync: u64, w: &mut [C], strength: f32) {
    let mut phasor = C::new(strength, 0.);
    for j in 0..36 + 8 * word.len() {
        let one = if j < 36 {
            sync >> (35 - j) & 1 != 0
        } else {
            bits(word, j - 36, 1) != 0
        };
        let delta = C::from_polar(1., if one { 0.94248 } else { -0.94248 });
        for sample in &mut w[j * 2..j * 2 + 2] {
            *sample += phasor;
            phasor *= delta;
        }
    }
}
