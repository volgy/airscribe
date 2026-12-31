//! Aircraft messages. Bit offsets are zero-based from the MSB of the payload.
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Band {
    Es,
    Uat,
}
impl Band {
    pub fn link(self) -> &'static str {
        match self {
            Self::Es => "1090ES",
            Self::Uat => "UAT",
        }
    }

    pub fn mhz(self) -> u32 {
        match self {
            Self::Es => 1090,
            Self::Uat => 978,
        }
    }
    pub fn rate(self) -> u32 {
        match self {
            Self::Es => 2_000_000,
            Self::Uat => 2_083_333,
        }
    }
}
pub const BANDS: [Band; 2] = [Band::Es, Band::Uat];
pub type Point = [f64; 2];

#[derive(Clone, Default, Debug)]
pub struct Report {
    pub id: Option<u32>,
    pub label: String,
    pub call: String,
    pub pos: Option<Point>,
    pub cpr: Option<Cpr>,
    pub altitude: Option<i32>,
    pub speed: Option<i32>,
    pub course: Option<i32>,
    pub climb: Option<i32>,
}

#[derive(Clone, Debug)]
pub struct Packet {
    pub band: Band,
    pub at: Instant,
    pub utc: u64,
    pub bytes: Vec<u8>,
    pub raw: Vec<u8>,
    pub scope: Vec<f32>,
    pub iq: std::sync::Arc<[rustfft::num_complex::Complex32]>,
    pub threshold: f32,
    pub fixes: usize,
    pub level: f32,
    pub report: Report,
}

pub fn bits(data: &[u8], start: usize, n: usize) -> u32 {
    (start..start + n).fold(0, |v, i| {
        v << 1 | u32::from((data[i / 8] >> (7 - i % 8)) & 1)
    })
}
pub fn crc(data: &[u8]) -> u32 {
    let mut reg = 0u32;
    for &byte in data {
        reg ^= (byte as u32) << 16;
        for _ in 0..8 {
            reg = (reg << 1) ^ if reg & 0x800000 != 0 { 0xfff409 } else { 0 };
        }
    }
    reg & 0xffffff
}
#[derive(Clone, Copy, Debug)]
pub struct Cpr {
    pub odd: bool,
    y: f64,
    x: f64,
}
pub fn zones(lat: f64) -> i32 {
    if lat.abs() >= 87.0 {
        return if lat.abs() == 87.0 { 2 } else { 1 };
    }
    use std::f64::consts::TAU;
    (TAU / (1.0 - (1.0 - (TAU / 60.0).cos()) / lat.to_radians().cos().powi(2)).acos()).floor()
        as i32
}
pub fn longitude(lon: f64) -> f64 {
    (lon + 180.).rem_euclid(360.) - 180.
}
impl Cpr {
    pub fn resolve(self, other: Self) -> Option<Point> {
        if self.odd == other.odd {
            return None;
        }
        let (a, b) = if self.odd {
            (other, self)
        } else {
            (self, other)
        };
        let j = (59. * a.y - 60. * b.y + 0.5).floor();
        let lat = |span: f64, y: f64| {
            let l = (j.rem_euclid(span) + y) * 360. / span;
            if l >= 270. { l - 360. } else { l }
        };
        let (even, odd) = (lat(60., a.y), lat(59., b.y));
        let n = zones(even);
        if even.abs() > 90. || odd.abs() > 90. || zones(odd) != n {
            return None;
        }
        let m = (a.x * (n - 1) as f64 - b.x * n as f64 + 0.5).floor();
        let ni = (n - i32::from(self.odd)).max(1) as f64;
        Some([
            if self.odd { odd } else { even },
            longitude(360. * (m.rem_euclid(ni) + self.x) / ni),
        ])
    }
}
fn signed(v: u32, neg: u32, scale: i32) -> Option<i32> {
    (v != 0).then_some((v as i32 - 1) * scale * if neg == 1 { -1 } else { 1 })
}
impl Report {
    fn movement(&mut self, n: Option<i32>, e: Option<i32>) {
        if let (Some(n), Some(e)) = (n, e) {
            let (n, e) = (n as f64, e as f64);
            self.speed = Some(n.hypot(e).round() as i32);
            if n != 0. || e != 0. {
                self.course = Some((e.atan2(n).to_degrees().round() as i32).rem_euclid(360));
            }
        }
    }
    pub fn es(d: &[u8]) -> Self {
        let b = |i, n| bits(d, i, n);
        let tc = b(32, 5);
        let mut r = Self {
            id: Some(b(8, 24)),
            ..Self::default()
        };
        let kind = match tc {
            1..=4 => {
                let call: String = (0..8)
                    .map(|i| match b(40 + i * 6, 6) as u8 {
                        c @ 1..=26 => (64 + c) as char,
                        c @ 48..=57 => c as char,
                        _ => ' ',
                    })
                    .collect();
                r.call = call.trim().to_owned();
                "Identification"
            }
            9..=18 | 20..=22 => {
                let alt = b(40, 12) as i32;
                if tc >= 20 {
                    r.altitude = Some((alt as f64 / 0.3048).round() as i32)
                } else if alt & 16 != 0 {
                    r.altitude = Some((((alt & 0xfe0) >> 1) | (alt & 15)) * 25 - 1000)
                }
                let odd = b(53, 1) == 1;
                r.cpr = Some(Cpr {
                    odd,
                    y: b(54, 17) as f64 / 131072.,
                    x: b(71, 17) as f64 / 131072.,
                });
                if odd {
                    "Airborne position / odd"
                } else {
                    "Airborne position / even"
                }
            }
            19 => {
                let sub = b(37, 3);
                if matches!(sub, 1 | 2) {
                    let scale = if sub == 2 { 4 } else { 1 };
                    r.movement(
                        signed(b(57, 10), b(56, 1), scale),
                        signed(b(46, 10), b(45, 1), scale),
                    );
                }
                r.climb = signed(b(69, 9), b(68, 1), 64);
                "Airborne velocity"
            }
            5..=8 => "Surface position",
            28 => "Aircraft status",
            29 => "Target state",
            31 => "Operational status",
            _ => "Extended squitter",
        };
        r.label = format!("{kind}  ·  DF{} TC{tc}", b(0, 5));
        r
    }
    pub fn uat(d: &[u8]) -> Self {
        let b = |i, n| bits(d, i, n);
        if d.len() == 432 {
            let mut offset = 8;
            let mut frames = 0;
            while b(50, 1) != 0 && offset + 2 <= d.len() {
                let size = bits(d, offset * 8, 9) as usize;
                if size == 0 || offset + 2 + size > d.len() {
                    break;
                }
                frames += 1;
                offset += 2 + size;
            }
            return Self {
                label: format!(
                    "Ground uplink  ·  site {}  ·  {} info frames",
                    b(56, 4),
                    frames
                ),
                pos: (b(47, 1) == 1).then(|| uat_position(b(0, 23), b(23, 24))),
                ..Self::default()
            };
        }
        let kind = b(0, 5);
        let mut r = Self {
            id: Some(b(8, 24)),
            label: format!(
                "{} message  ·  Type {kind} / AQ {}",
                if kind == 0 { "Basic" } else { "Long" },
                b(5, 3)
            ),
            ..Self::default()
        };
        if kind > 10 {
            return r;
        }
        if b(32, 23) != 0 || b(55, 24) != 0 || b(92, 4) != 0 {
            r.pos = Some(uat_position(b(32, 23), b(55, 24)))
        }
        if b(80, 12) != 0 {
            r.altitude = Some((b(80, 12) as i32 - 41) * 25)
        }
        match b(96, 2) {
            ag @ 0..=1 => {
                let scale = if ag == 1 { 4 } else { 1 };
                r.movement(
                    signed(b(100, 10), b(99, 1), scale),
                    signed(b(111, 10), b(110, 1), scale),
                );
                r.climb = signed(b(123, 9), b(122, 1), 64);
            }
            2 => {
                r.speed = signed(b(100, 10), 0, 1);
                if b(110, 2) == 1 {
                    r.course = Some((b(112, 9) * 360 / 512) as i32)
                }
            }
            _ => (),
        }
        if matches!(kind, 1 | 3) && d.len() >= 27 && b(214, 1) == 1 {
            let mut call = String::new();
            for i in 0..3 {
                let v = b(136 + i * 16, 16);
                for div in [1600, 40, 1] {
                    if i == 0 && div == 1600 {
                        continue;
                    }
                    call.push(BASE40[((v / div) % 40) as usize] as char);
                }
            }
            r.call = call.trim_end_matches([' ', '*']).to_owned();
        }
        r
    }
}
pub const BASE40: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ *??";
fn uat_position(lat: u32, lon: u32) -> Point {
    let k = 360. / 16777216.;
    let lat = lat as f64 * k;
    [
        if lat > 90. { lat - 180. } else { lat },
        longitude(lon as f64 * k),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    fn parse(s: &str) -> Report {
        let d: Vec<_> = (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
            .collect();
        assert_eq!(crc(&d), 0);
        Report::es(&d)
    }
    #[test]
    fn published_examples() {
        let a = parse("8D40621D58C382D690C8AC2863A7");
        let b = parse("8D40621D58C386435CC412692AD6");
        assert_eq!(a.altitude, Some(38000));
        let [lat, lon] = a.cpr.unwrap().resolve(b.cpr.unwrap()).unwrap();
        assert!((lat - 52.2572).abs() < 0.0001 && (lon - 3.91937).abs() < 0.0001);
        assert_eq!(parse("8D4840D6202CC371C32CE0576098").call, "KLM1023");
        let v = parse("8D485020994409940838175B284F");
        assert_eq!(
            (v.speed, v.course, v.climb),
            (Some(159), Some(183), Some(-832))
        );
    }
}
