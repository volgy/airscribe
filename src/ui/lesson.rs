use super::*;
use crate::dsp::correct;
use crate::fec::Code;

#[derive(Default)]
pub struct Lesson {
    pub(super) flip: Option<usize>,
    pub(super) field: Option<(usize, usize)>,
    sync: bool,
}

impl Lesson {
    // Field offsets address the decoded payload. The grid is in on-air order.
    fn selected_bits(&self, byte: usize, uplink: bool) -> std::ops::Range<usize> {
        let Some((first, len)) = self.field else {
            return 0..0;
        };
        let payload = if uplink {
            // Each of the six interleaved blocks carries 72 data bytes before parity.
            if byte / 6 >= 72 {
                return 0..0;
            }
            byte % 6 * 72 + byte / 6
        } else {
            byte
        };
        let offset = payload * 8;
        let local = |bit: usize| bit.saturating_sub(offset).min(8);
        local(first)..local(first + len)
    }
}

struct Field(usize, usize, &'static str, String);
fn fields(a: &Packet) -> Vec<Field> {
    let d = &a.bytes;
    let b = |i, n| bits(d, i, n);
    let mut list = vec![];
    let mut add = |i, n, title, msg| list.push(Field(i, n, title, msg));
    let r = &a.report;
    let pos = r.pos.map(|p| format!("{:.5}°, {:.5}°", p[0], p[1]));
    if a.band == Band::Es {
        add(
            0,
            5,
            "Downlink format",
            format!("DF{}   Extended squitter", b(0, 5)),
        );
        add(
            5,
            3,
            if b(0, 5) == 17 {
                "Capability"
            } else {
                "Control field"
            },
            b(5, 3).to_string(),
        );
        add(
            8,
            24,
            if b(0, 5) == 17 {
                "ICAO aircraft address"
            } else {
                "Address / identifier"
            },
            format!("{:06X}", b(8, 24)),
        );
        add(
            32,
            5,
            "Type code",
            format!("TC{}   {}", b(32, 5), r.label.split("  ·").next().unwrap()),
        );
        match b(32, 5) {
            1..=4 => {
                add(37, 3, "Category", b(37, 3).to_string());
                add(
                    40,
                    48,
                    "Callsign",
                    format!("{}   •   8 six-bit characters", r.call),
                );
            }
            9..=18 | 20..=22 => {
                let alt = b(40, 12);
                let why = if b(32, 5) >= 20 {
                    format!("{alt} metres")
                } else if alt & 16 != 0 {
                    format!(
                        "Q = 1   •   {} × 25 − 1000",
                        ((alt & 0xfe0) >> 1) | (alt & 15)
                    )
                } else {
                    "Q = 0   •   Gillham code".into()
                };
                add(
                    40,
                    12,
                    "Altitude",
                    format!("{why}   •   {} ft", number(r.altitude)),
                );
                add(
                    53,
                    1,
                    "CPR format",
                    if b(53, 1) == 1 {
                        "Odd".into()
                    } else {
                        "Even".into()
                    },
                );
                add(54, 17, "CPR latitude", format!("{} / 131072", b(54, 17)));
                add(71, 17, "CPR longitude", format!("{} / 131072", b(71, 17)));
                add(
                    53,
                    35,
                    "Global position",
                    pos.unwrap_or_else(|| "Needs opposite parity within 10 s".into()),
                );
            }
            19 => {
                add(37, 3, "Subtype", b(37, 3).to_string());
                if b(37, 3) <= 2 && b(37, 3) > 0 {
                    add(
                        45,
                        11,
                        "East / west",
                        format!(
                            "{}  •  magnitude code {}",
                            if b(45, 1) == 0 { "E" } else { "W" },
                            b(46, 10)
                        ),
                    );
                    add(
                        56,
                        11,
                        "North / south",
                        format!(
                            "{}  •  magnitude code {}",
                            if b(56, 1) == 0 { "N" } else { "S" },
                            b(57, 10)
                        ),
                    );
                    add(
                        45,
                        22,
                        "Ground vector",
                        format!("{} kt   •   {}°", number(r.speed), number(r.course)),
                    );
                }
                add(
                    68,
                    10,
                    "Vertical rate",
                    format!("{} ft/min   •   64 ft/min steps", number(r.climb)),
                );
            }
            _ => add(37, 51, "Message data", "Type-specific payload".into()),
        }
        add(
            88,
            24,
            "CRC parity",
            format!("0x{:06X}   •   frame remainder 0", b(88, 24)),
        );
    } else if d.len() == 432 {
        add(
            0,
            47,
            "Station position",
            pos.unwrap_or_else(|| "Invalid position flag".into()),
        );
        add(50, 1, "Application valid", b(50, 1).to_string());
        add(51, 5, "Slot", b(51, 5).to_string());
        add(56, 4, "Site", b(56, 4).to_string());
    } else {
        add(0, 5, "Payload type", b(0, 5).to_string());
        add(5, 3, "Address qualifier", b(5, 3).to_string());
        add(8, 24, "Address", format!("{:06X}", b(8, 24)));
        if b(0, 5) <= 10 {
            add(
                32,
                23,
                "Latitude",
                format!("{} × 360 / 2²⁴  (wrap at 90°)", b(32, 23)),
            );
            add(
                55,
                24,
                "Longitude",
                format!("{} × 360 / 2²⁴  (wrap at 180°)", b(55, 24)),
            );
            add(
                32,
                47,
                "Position",
                pos.unwrap_or_else(|| "Unavailable".into()),
            );
            add(
                80,
                12,
                "Altitude",
                if b(80, 12) == 0 {
                    "Unavailable".into()
                } else {
                    format!("({} − 41) × 25   •   {} ft", b(80, 12), number(r.altitude))
                },
            );
            add(92, 4, "Integrity (NIC)", b(92, 4).to_string());
            add(
                96,
                2,
                "Air / ground",
                ["Airborne", "Supersonic", "On ground", "Reserved"][b(96, 2) as usize].into(),
            );
            add(
                99,
                22,
                "Ground vector",
                format!("{} kt   •   {}°", number(r.speed), number(r.course)),
            );
            if !r.call.is_empty() {
                add(136, 48, "Callsign", format!("{}   •   base 40", r.call))
            }
        }
    }
    list
}

// The transmitter interleaves six 92-byte blocks on a ground uplink.
fn wire(payload: usize, up: bool) -> usize {
    if up {
        payload % 72 * 6 + payload / 72
    } else {
        payload
    }
}

fn sample_marker(p: &Painter, at: Pos2, imag: bool) {
    if imag {
        p.rect_filled(Rect::from_center_size(at, Vec2::splat(6.)), 0., TRACE_Q);
    } else {
        p.circle_filled(at, 3.3, TRACE_I);
    }
}

impl App {
    pub fn teach(&mut self, ui: &mut Ui, r: Rect) {
        let p = panel(ui, r);
        let x = r.left() + 16.;
        let y = r.top();
        let w = r.width() - 32.;
        let frozen = self.traffic.held.is_some();
        if button(
            ui,
            rect(x + w - 82., y + 9., 82., 26.),
            if frozen { "Resume" } else { "Hold" },
            frozen,
        ) {
            self.hold();
            self.lesson = Default::default();
        }
        let Some(a) = self.traffic.current() else {
            p.text(
                r.center(),
                Align2::CENTER_CENTER,
                "Waiting for a verified packet",
                FontId::proportional(19.),
                SOFT,
            );
            return;
        };
        let es = a.band == Band::Es;
        let up = a.bytes.len() == 432;
        let c = if es { ES } else { UAT };
        let mut hold = false;
        self.byte = self.byte.min(a.raw.len() - 1);
        let l = &mut self.lesson;
        if !frozen {
            l.flip = None;
            l.field = None;
        }
        label(
            &p,
            x,
            y + 22.,
            format!("{}    /    {}", a.band.link(), a.report.label),
            19.,
            c,
        );
        mono(
            &p,
            x,
            y + 49.,
            format!(
                "{}.{:03} UTC    {} MHz    {:.1} dBFS    {} I/Q pairs    {:.4} MS/s",
                clock(a.utc),
                a.utc % 1000,
                a.band.mhz(),
                a.level,
                a.iq.len(),
                a.band.rate() as f32 / 1e6
            ),
            12.,
            SOFT,
        );
        line(&p, pos2(x, y + 66.), pos2(x + w, y + 66.), EDGE);
        label(&p, x, y + 88., "01    Complex samples", 17., INK);
        for (dx, name, color, imag) in [(176., "I", TRACE_I, false), (224., "Q", TRACE_Q, true)] {
            let at = pos2(x + dx, y + 89.);
            p.line_segment([at - vec2(9., 0.), at + vec2(9., 0.)], (2., color));
            sample_marker(&p, at, imag);
            mono(&p, at.x + 14., at.y, name, 14., color);
        }
        if button(
            ui,
            rect(x + w - 264., y + 76., 96., 25.),
            if es { "Preamble" } else { "Sync word" },
            l.sync,
        ) {
            l.sync = !l.sync;
            hold = true;
        }
        for (j, s) in ["<", ">"].iter().enumerate() {
            if button(
                ui,
                rect(x + w - 154. + j as f32 * 124., y + 76., 30., 25.),
                s,
                false,
            ) {
                self.byte = if j == 0 {
                    self.byte.saturating_sub(1)
                } else {
                    (self.byte + 1).min(a.raw.len() - 1)
                };
                l.sync = false;
                if l.selected_bits(self.byte, up).is_empty() {
                    l.field = None;
                }
                hold = true;
            }
        }
        mono(
            &p,
            x + w - 113.,
            y + 89.,
            format!("Byte {:03}", self.byte),
            13.,
            c,
        );
        let sync = if es { 16 } else { 72 };
        let start = if l.sync { 0 } else { sync + 16 * self.byte };
        let count = if l.sync { sync } else { 16 };
        let samples = &a.iq[start..start + count];
        let max = samples.iter().map(|v| v.norm()).fold(0.001_f32, f32::max);
        let xj = |j: usize| x + (j as f32 + 0.5) * w / count as f32;
        let selected_bits = l.selected_bits(self.byte, up);
        let chart = |top: f32, h: f32| {
            let area = rect(x, y + top, w, h);
            p.rect_filled(area, 3., BG);
            if !l.sync && !selected_bits.is_empty() {
                let bit_w = w / 8.;
                let left = x + selected_bits.start as f32 * bit_w;
                p.rect_filled(
                    rect(left, area.top(), selected_bits.len() as f32 * bit_w, h),
                    0.,
                    tint(c),
                );
            }
            line(&p, area.left_center(), area.right_center(), EDGE);
            for j in 0..count / 2 {
                let sx = x + j as f32 * w * 2. / count as f32;
                line(&p, pos2(sx, area.top()), pos2(sx, area.bottom()), EDGE);
            }
            area
        };
        let iq = chart(108., 74.);
        for (color, imag) in [(TRACE_I, false), (TRACE_Q, true)] {
            let path = samples
                .iter()
                .enumerate()
                .map(|(j, v)| {
                    let h = if imag { v.im } else { v.re };
                    let point = pos2(xj(j), iq.center().y - 31. * h / max);
                    sample_marker(&p, point, imag);
                    point
                })
                .collect();
            p.add(Shape::line(path, Stroke::new(2_f32, color)));
        }
        label(
            &p,
            x,
            y + 202.,
            if es {
                "02    Envelope     |I + jQ|"
            } else {
                "02    Phase change     arg(conj(z₀) × z₁)"
            },
            17.,
            INK,
        );
        right(
            &p,
            x + w,
            y + 202.,
            if es {
                "PPM   /   1.00 µs per bit".to_string()
            } else {
                format!("CPFSK   /   threshold {:+.3} rad", a.threshold)
            },
            12.,
            SOFT,
        );
        let plot = chart(220., 70.);
        if es {
            for (j, s) in samples.iter().enumerate() {
                let h = s.norm() / max * 60.;
                let bw = w / count as f32 * 0.65;
                p.rect_filled(rect(xj(j) - bw / 2., plot.bottom() - 4. - h, bw, h), 2., c);
            }
        } else {
            let sy = |v: f32| plot.center().y - v * 10.;
            line(
                &p,
                pos2(x, sy(a.threshold)),
                pos2(x + w, sy(a.threshold)),
                REFERENCE,
            );
            for j in 0..count / 2 {
                let at = pos2((xj(j * 2) + xj(j * 2 + 1)) / 2., sy(a.scope[start / 2 + j]));
                p.line_segment([pos2(at.x, sy(a.threshold)), at], (2., c));
                p.circle_filled(at, 3., c);
            }
        }
        let mut trial = a.raw.clone();
        if l.sync {
            label(
                &p,
                x,
                y + 316.,
                if es {
                    "Four pulses mark the start at 0, 1, 3.5 and 4.5 µs. The first data bit follows at 8 µs."
                } else if up {
                    "36-bit uplink sync   •   0x153225B1D   •   two samples per bit"
                } else {
                    "36-bit downlink sync   •   0xEACDDA4E2   •   two samples per bit"
                },
                15.,
                SOFT,
            );
        } else {
            for j in 0..8 {
                let n = self.byte * 8 + j;
                let area = rect(x + j as f32 * w / 8. + 2., y + 295., w / 8. - 4., 28.);
                let flipped = l.flip == Some(n);
                let res = hit(ui, area, ("flip", j))
                    .on_hover_text("Flip this bit in a copy and test the decoder");
                if res.clicked() {
                    l.flip = if flipped { None } else { Some(n) };
                    hold = true;
                }
                p.rect_filled(
                    area,
                    8.,
                    if flipped {
                        CAUTION.gamma_multiply(0.22)
                    } else if res.hovered() {
                        HOVER
                    } else {
                        CONTROL
                    },
                );
                p.text(
                    area.center(),
                    Align2::CENTER_CENTER,
                    bits(&a.raw, n, 1) ^ u32::from(flipped),
                    FontId::monospace(16.),
                    if flipped { CAUTION } else { c },
                );
            }
            label(
                &p,
                x,
                y + 341.,
                if es {
                    "The stronger half wins. First half = 1, second half = 0."
                } else {
                    "Phase change above the sync-derived threshold = 1, otherwise 0."
                },
                15.,
                SOFT,
            );
            right(
                &p,
                x + w,
                y + 341.,
                format!("RX  {:08b}  /  {:02X}", a.raw[self.byte], a.raw[self.byte]),
                12.,
                INK,
            );
        }
        if let Some(n) = l.flip
            && n < trial.len() * 8
        {
            trial[n / 8] ^= 1 << (7 - n % 8);
        }
        let (status, rejected) = if es {
            let rem = crc(&trial);
            (
                format!(
                    "CRC-24   /   remainder {rem:06X}   /   {}",
                    if rem == 0 { "ACCEPT" } else { "REJECT" }
                ),
                rem != 0,
            )
        } else {
            let repaired = if l.flip.is_some() {
                correct(&Code::new(), &trial, up).map(|(_, n)| n)
            } else {
                Some(a.fixes)
            };
            (
                format!(
                    "Reed–Solomon   /   {} payload + {} parity bytes   /   {}",
                    a.bytes.len(),
                    a.raw.len() - a.bytes.len(),
                    repaired
                        .map(|n| format!("{n} corrected"))
                        .unwrap_or_else(|| "REJECT".into())
                ),
                repaired.is_none(),
            )
        };
        line(&p, pos2(x, y + 360.), pos2(x + w, y + 360.), EDGE);
        label(&p, x, y + 380., "03    Integrity", 17., INK);
        mono(
            &p,
            x + 122.,
            y + 381.,
            status,
            12.,
            if rejected {
                FAULT
            } else if l.flip.is_some() {
                CAUTION
            } else {
                INK
            },
        );
        if let Some(n) = l.flip {
            label(
                &p,
                x,
                y + 405.,
                format!(
                    "Experiment active   •   bit {} inverted in a copy. Original fields below.",
                    n + 1
                ),
                15.,
                CAUTION,
            );
            if button(ui, rect(x + w - 78., y + 393., 78., 24.), "Restore", false) {
                l.flip = None
            }
        } else {
            label(
                &p,
                x,
                y + 405.,
                "Click a bit to test an error. Select any received byte or decoded field to trace it back to I/Q.",
                15.,
                SOFT,
            );
        }
        let body = rect(x, y + 426., w, r.height() - 440.);
        ui.scope_builder(UiBuilder::new().max_rect(body), |ui| {
            ScrollArea::vertical()
                .max_height(body.height())
                .show(ui, |ui| {
                    ui.set_min_width(w - 18.);
                    let mut at = ui.cursor().min;
                    let columns = ((w - 28.) / 33.) as usize;
                    for (j, b) in a.raw.iter().enumerate() {
                        let cell = rect(
                            at.x + (j % columns) as f32 * 33.,
                            at.y + (j / columns) as f32 * 25.,
                            31.,
                            23.,
                        );
                        let res = hit(ui, cell, ("wire", j))
                            .on_hover_text(format!("On-air byte {j}   {b:08b}"));
                        let in_field = !l.selected_bits(j, up).is_empty();
                        if res.clicked() {
                            self.byte = j;
                            l.sync = false;
                            if !in_field {
                                l.field = None;
                            }
                            hold = true;
                        }
                        let active = j == self.byte && !l.sync;
                        packets::byte_cell(
                            ui.painter(),
                            cell,
                            *b,
                            c,
                            active,
                            res.hovered() || (!l.sync && in_field),
                        );
                    }
                    at.y += a.raw.len().div_ceil(columns) as f32 * 25. + 20.;
                    label(ui.painter(), at.x, at.y, "04    Decoded fields", 17., INK);
                    mono(
                        ui.painter(),
                        at.x + 165.,
                        at.y,
                        "BIT 1 = FIRST PAYLOAD BIT   /   MSB FIRST",
                        11.,
                        SOFT,
                    );
                    at.y += 16.;
                    for Field(first, n, title, value) in fields(a) {
                        let area = rect(at.x, at.y, w - 20., 26.);
                        let response = hit(ui, area, ("field", first, n));
                        if response.clicked() {
                            self.byte = wire(first / 8, up);
                            l.field = Some((first, n));
                            l.sync = false;
                            hold = true;
                        }
                        let p = ui.painter();
                        highlight(p, area, l.field == Some((first, n)), response.hovered(), c);
                        let yy = area.center().y;
                        mono(
                            p,
                            at.x + 5.,
                            yy,
                            format!("{:03}–{:03}", first + 1, first + n),
                            12.,
                            c,
                        );
                        label(p, at.x + 95., yy, title, 15., INK);
                        mono(p, at.x + 244., yy, value, 12., SOFT);
                        at.y += 27.;
                    }
                    ui.allocate_space(vec2(w - 18., at.y - ui.cursor().min.y + 5.));
                });
        });
        if hold {
            self.traffic.held = Some(a.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn field_highlights_follow_wire_order_and_partial_bytes() {
        let mut lesson = Lesson {
            field: Some((80, 12)),
            ..Default::default()
        };
        assert_eq!(lesson.selected_bits(10, false), 0..8);
        assert_eq!(lesson.selected_bits(11, false), 0..4);
        assert!(lesson.selected_bits(12, false).is_empty());
        lesson.field = Some((55, 24));
        assert_eq!(lesson.selected_bits(6, false), 7..8);
        assert_eq!(lesson.selected_bits(9, false), 0..7);
        lesson.field = Some((0, 47));
        let highlighted: Vec<_> = (0..552)
            .filter(|&j| !lesson.selected_bits(j, true).is_empty())
            .collect();
        assert_eq!(highlighted, [0, 6, 12, 18, 24, 30]);
        assert_eq!(lesson.selected_bits(30, true), 0..7);
    }
}
