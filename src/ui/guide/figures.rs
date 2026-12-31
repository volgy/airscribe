//! Teaching models use local state. No control here touches the receiver.
use super::*;

pub(super) struct Figures {
    atlas: Option<TextureHandle>,
    antenna: usize,
    focus: usize,
    service: usize,
    byte: u8,
    offset_khz: f32,
    tone_mhz: f32,
}

impl Default for Figures {
    fn default() -> Self {
        Self {
            atlas: None,
            antenna: 5,
            focus: 0,
            service: 11,
            byte: 0x8d,
            offset_khz: 0.,
            tone_mhz: 1.2,
        }
    }
}

fn rows(page: &Page) -> Vec<Vec<String>> {
    let table = page
        .blocks
        .iter()
        .find(|n| matches!(n, Node::Table(_)))
        .unwrap();
    table
        .children()
        .unwrap()
        .iter()
        .skip(1)
        .map(|r| r.children().unwrap().iter().map(Node::to_string).collect())
        .collect()
}

impl Figures {
    pub(super) fn draw(&mut self, ui: &mut Ui, url: &str, page: &Page) {
        Frame::NONE
            .inner_margin(12)
            .fill(BG)
            .corner_radius(6.)
            .stroke((1., EDGE))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing = vec2(7., 7.);
                match url {
                    "figures/antennas.svg" => self.atlas(ui, &rows(page)),
                    "figures/spectrum.svg" => self.spectrum(ui, &rows(page)),
                    "figures/ppm.svg" => self.ppm(ui),
                    "figures/phase.svg" => self.rotations(ui, false),
                    "figures/alias.svg" => self.rotations(ui, true),
                    _ => {
                        ui.label(url);
                    }
                }
            });
    }

    fn atlas(&mut self, ui: &mut Ui, rows: &[Vec<String>]) {
        let atlas = self.atlas.get_or_insert_with(|| {
            let data = eframe::icon_data::from_png_bytes(include_bytes!(
                "../../../docs/figures/antennas.png"
            ))
            .unwrap();
            let image = ColorImage::from_rgba_unmultiplied(
                [data.width as usize, data.height as usize],
                &data.rgba,
            );
            ui.ctx()
                .load_texture("antennas", image, TextureOptions::LINEAR)
        });
        let scale = ui.available_width() / 1080.;
        let r = ui.image((atlas.id(), atlas.size_vec2() * scale)).rect;
        for (i, (x, y)) in [
            (110., 104.),
            (258., 62.),
            (365., 91.),
            (574., 58.),
            (851., 54.),
            (733., 93.),
            (460., 321.),
            (232., 307.),
        ]
        .into_iter()
        .enumerate()
        {
            let point = r.min + vec2(x, y) * scale;
            let res = hit(ui, Rect::from_center_size(point, Vec2::splat(36.)), i)
                .on_hover_text(&rows[i][1]);
            if res.clicked() {
                self.antenna = i;
            }
            if res.hovered() || self.antenna == i {
                ui.painter().circle_stroke(point, 23. * scale, (2., FOCUS));
            }
        }
        ui.horizontal(|ui| {
            ui.label(RichText::new("SELECT ANTENNA").monospace().color(SOFT));
            for (i, row) in rows.iter().enumerate() {
                ui.selectable_value(&mut self.antenna, i, &row[0]);
            }
        });
        let row = &rows[self.antenna];
        ui.label(RichText::new(&row[1]).color(FOCUS).size(18.));
        ui.label(RichText::new(&row[2]).font(FontId::new(16., reading_family())));
    }

    fn spectrum(&mut self, ui: &mut Ui, rows: &[Vec<String>]) {
        ui.horizontal_wrapped(|ui| {
            for (i, title) in [
                "All · log MHz",
                "108–137",
                "950–1250",
                "1500–1700",
                "4000–5200",
            ]
            .iter()
            .enumerate()
            {
                if ui.selectable_value(&mut self.focus, i, *title).changed() {
                    self.service = usize::MAX;
                }
            }
        });
        let (lo, hi, step) = [
            (-1., 5., 1.),
            (108., 137., 5.),
            (950., 1250., 50.),
            (1500., 1700., 50.),
            (4000., 5200., 200.),
        ][self.focus];
        let log = self.focus == 0;
        let axis = |v: f32| if log { v.log10() } else { v };
        let mut bands = vec![];
        for (i, row) in rows.iter().enumerate() {
            let mut parts = row[1].split('–').map(|s| axis(s.parse().unwrap()));
            let a = parts.next().unwrap();
            let b = parts.next().unwrap_or(a);
            if b >= lo && a <= hi {
                bands.push((i, a.max(lo), b.min(hi)));
            }
        }
        if !bands.iter().any(|b| b.0 == self.service) {
            self.service = bands[0].0;
        }
        let (_, r) = ui.allocate_space(vec2(ui.available_width(), 32. + 24. * bands.len() as f32));
        let p = ui.painter_at(r);
        let x = |v: f32| r.left() + 175. + (v - lo) / (hi - lo) * (r.width() - 282.);
        for n in 0..=(((hi - lo) / step) as i32) {
            let t = lo + step * n as f32;
            let value = if log { 10f32.powf(t) } else { t };
            p.text(
                pos2(x(t), r.top() + 11.),
                Align2::CENTER_CENTER,
                value.to_string(),
                FontId::monospace(11.),
                SOFT,
            );
            line(&p, pos2(x(t), r.top() + 26.), pos2(x(t), r.bottom()), EDGE);
        }
        right(&p, r.right() - 4., r.top() + 11., "MHz", 12., SOFT);
        right(&p, r.left() + 145., r.top() + 11., "ROLE", 11., SOFT);
        for (j, (i, a, b)) in bands.iter().copied().enumerate() {
            let row = &rows[i];
            let y = r.top() + 42. + 24. * j as f32;
            let area = rect(r.left(), y - 12., r.width(), 24.);
            let res = hit(ui, area, i);
            if res.clicked() {
                self.service = i;
            }
            highlight(&p, area, self.service == i, res.hovered(), FOCUS);
            let role = match row[2].as_str() {
                "Receive" => "RX",
                "Transmit" => "TX",
                _ => "RX/TX",
            };
            let c = match row[1].as_str() {
                "1090" => ES,
                "978" => UAT,
                _ => REFERENCE,
            };
            label(&p, r.left() + 7., y, &row[0], 14., c);
            right(&p, r.left() + 145., y, role, 11., SOFT);
            line(&p, pos2(x(lo), y), pos2(x(hi), y), EDGE);
            p.line_segment([pos2(x(a), y), pos2(x(b), y)], Stroke::new(7_f32, c));
            dot(&p, pos2(x(a), y), c);
            right(&p, r.right() - 4., y, &row[1], 12., c);
        }
        ui.colored_label(
            SOFT,
            "RX  Receive     TX  Transmit     /     Select a row to inspect",
        );
        let row = &rows[self.service];
        ui.label(
            RichText::new(format!("{}   /   {} MHz   ·   {}", row[0], row[1], row[3])).size(16.),
        );
    }

    fn ppm(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(format!(
                    "BYTE 0   0x{:02X}     DF {:02}     LOW 3 BITS  {:03b}",
                    self.byte,
                    self.byte >> 3,
                    self.byte & 7
                ))
                .monospace()
                .size(15.)
                .color(ES),
            );
            if ui.button("Reset to 8D").clicked() {
                self.byte = 0x8d;
            }
        });
        let (_, r) = ui.allocate_space(vec2(ui.available_width(), 172.));
        let p = ui.painter_at(r);
        let x = |slot: usize| r.left() + 12. + slot as f32 * (r.width() - 24.) / 32.;
        let y = r.top();
        mono(&p, x(0), y + 13., "PREAMBLE", 13., REFERENCE);
        mono(&p, x(16), y + 13., "CLICK A BIT TO MOVE ITS PULSE", 12., ES);
        for i in 0..=16 {
            let u = x(2 * i);
            line(&p, pos2(u, y + 32.), pos2(u, y + 139.), EDGE);
            p.text(
                pos2(u, y + 155.),
                Align2::CENTER_CENTER,
                i.to_string(),
                FontId::monospace(12.),
                SOFT,
            );
            if (8..16).contains(&i) {
                let mask = 1 << (15 - i);
                let area = rect(u + 1., y + 28., x(2 * i + 2) - u - 2., 111.);
                let res = hit(ui, area, i);
                if res.clicked() {
                    self.byte ^= mask;
                }
                let c = if res.hovered() { FOCUS } else { ES };
                p.rect_filled(
                    area,
                    3.,
                    c.gamma_multiply(if res.hovered() { 0.16 } else { 0.06 }),
                );
                p.text(
                    pos2(area.center().x, y + 46.),
                    Align2::CENTER_CENTER,
                    if self.byte & mask != 0 { "1" } else { "0" },
                    FontId::monospace(18.),
                    c,
                );
            }
        }
        let mut prev = y + 132.;
        for slot in 0..32 {
            let level = if pulse(self.byte, slot) {
                y + 77.
            } else {
                y + 132.
            };
            let stroke = Stroke::new(2.5_f32, if slot < 16 { REFERENCE } else { ES });
            p.line_segment([pos2(x(slot), prev), pos2(x(slot), level)], stroke);
            p.line_segment([pos2(x(slot), level), pos2(x(slot + 1), level)], stroke);
            prev = level;
        }
        ui.colored_label(
            SOFT,
            "Time in µs   /   Ideal envelope   /   Each slot lasts 0.5 µs",
        );
    }

    fn rotations(&mut self, ui: &mut Ui, alias: bool) {
        let (a, b) = if alias {
            ui.horizontal_wrapped(|ui| {
                ui.label("Tone offset");
                ui.add(
                    Slider::new(&mut self.tone_mhz, -2.5..=2.5)
                        .step_by(0.01)
                        .suffix(" MHz"),
                );
                if ui.button("Reset").clicked() {
                    self.tone_mhz = 1.2;
                }
            });
            let step = self.tone_mhz * 180.;
            (step, fold(step))
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.label("Carrier error");
                ui.add(
                    Slider::new(&mut self.offset_khz, -400.0..=400.0)
                        .step_by(1.)
                        .suffix(" kHz"),
                );
                if ui.button("Reset").clicked() {
                    self.offset_khz = 0.;
                }
            });
            let bias = self.offset_khz * 0.48 * 0.36;
            (bias + 54., bias - 54.)
        };
        let (_, r) = ui.allocate_space(vec2(ui.available_width(), 216.));
        for (i, step) in [a, b].into_iter().enumerate() {
            let c = if alias { INK } else { UAT };
            let center = pos2(
                r.left() + r.width() * (0.25 + 0.5 * i as f32),
                r.top() + 108.,
            );
            let name = if alias {
                format!(
                    "{}  {:+.2} MHz",
                    if i == 0 { "INPUT" } else { "SAMPLED" },
                    step / 180.
                )
            } else {
                format!(
                    "BIT {}   {:+.1} kHz",
                    1 - i,
                    self.offset_khz + if i == 0 { 312.5 } else { -312.5 }
                )
            };
            let p = ui.painter_at(r);
            for (dy, text) in [(-98., name), (98., format!("{step:+.1}° / sample"))] {
                p.text(
                    center + vec2(0., dy),
                    Align2::CENTER_CENTER,
                    text,
                    FontId::monospace(14.),
                    c,
                );
            }
            let radius = 63.;
            p.circle_stroke(center, radius, (1., EDGE));
            for (axis, title) in [(Vec2::X, "I"), (-Vec2::Y, "Q")] {
                line(&p, center - axis * 75., center + axis * 75., EDGE);
                let at = center + axis * 76. + vec2(6., 0.);
                mono(&p, at.x, at.y, title, 12., SOFT);
            }
            // Trace the continuous first step separately from the sampled chords.
            let arc = |t: f32| center + Vec2::angled(-t * step.to_radians()) * (radius - 8.);
            if step.abs() > 3. {
                let path = (0..=64).map(|n| arc(n as f32 / 64.)).collect();
                p.add(Shape::line(
                    path,
                    Stroke::new(1.5_f32, c.gamma_multiply(0.7)),
                ));
                let tail = arc(1. - (14. / step.abs()).min(1.));
                p.arrow(tail, arc(1.) - tail, Stroke::new(1.5_f32, c));
            }
            let mut prev = center;
            for n in 0..if alias { 5 } else { 2 } {
                let point = center + Vec2::angled(-(n as f32) * step.to_radians()) * radius;
                if n == 0 || !alias {
                    line(&p, center, point, c);
                } else if prev.distance(point) > 1. {
                    p.arrow(prev, point - prev, Stroke::new(1.6_f32, c));
                }
                dot(&p, point, c);
                prev = point;
            }
            p.circle_stroke(center + Vec2::X * radius, 5., (2., FOCUS));
        }
        if alias {
            ui.colored_label(
                SOFT,
                "Five samples at 2 MS/s   /   The arc shows the first step from the ring. Try +2 MHz.",
            );
        } else {
            ui.colored_label(
                if b >= 0. || a <= 0. { CAUTION } else { SOFT },
                format!(
                    "Midpoint  {:+.1}°   /   {}",
                    (a + b) / 2.,
                    if b >= 0. || a <= 0. {
                        "One symbol has reached or crossed zero."
                    } else {
                        "The two rotations have opposite signs."
                    }
                ),
            );
        }
    }
}

fn fold(degrees: f32) -> f32 {
    (degrees + 180.).rem_euclid(360.) - 180.
}

fn pulse(byte: u8, slot: usize) -> bool {
    if slot < 16 {
        matches!(slot, 0 | 2 | 7 | 9)
    } else {
        ((byte >> (15 - slot / 2)) & 1) as usize != slot % 2
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frequency_wheel_wraps_at_nyquist() {
        assert_eq!(fold(216.), -144.);
        assert_eq!(fold(-216.), 144.);
        assert_eq!(fold(180.), -180.);
        assert_eq!(fold(360.), 0.);
    }

    #[test]
    fn example_byte_has_a_single_pulse_per_bit_msb_first() {
        let active: Vec<_> = (0..32).filter(|&i| pulse(0x8d, i)).collect();
        assert_eq!(active, [0, 2, 7, 9, 16, 19, 21, 23, 24, 26, 29, 30]);
        for byte in 0..=255 {
            for slot in (16..32).step_by(2) {
                assert_ne!(pulse(byte, slot), pulse(byte, slot + 1));
            }
        }
    }
}
