use super::*;
use crate::dsp::LEVELS;
use crate::engine::Order;
use std::collections::VecDeque;

pub struct Display {
    phosphor: bool,
    per_hz: bool,
    persistence: f32,
    floor: f32,
    ceiling: f32,
    contrast: f32,
}
impl Default for Display {
    fn default() -> Self {
        Self {
            phosphor: true,
            per_hz: false,
            persistence: 1.4,
            floor: -78.,
            ceiling: -12.,
            contrast: 1.,
        }
    }
}
const ROWS: usize = 180;
pub struct Scope {
    seconds: f32,
    mean: [f32; N],
    peak: [f32; N],
    history: Vec<Color32>,
    density: Vec<f32>,
    glow: Option<TextureHandle>,
    texture: Option<TextureHandle>,
    pub rate: f32,
    at: Instant,
    count: u64,
}
impl Default for Scope {
    fn default() -> Self {
        Self {
            seconds: 0.,
            mean: [-120.; N],
            peak: [-120.; N],
            history: vec![BG; N * ROWS],
            density: vec![0.; N * LEVELS],
            glow: None,
            texture: None,
            rate: 0.,
            at: Instant::now(),
            count: 0,
        }
    }
}
fn palette(v: f32, i: usize) -> Color32 {
    let stops = [
        rgb(7, 13, 22),
        rgb(17, 34, 54),
        rgb(19, 72, 98),
        if i == 0 {
            rgb(20, 148, 138)
        } else {
            rgb(27, 124, 200)
        },
        COLORS[i],
        rgb(255, 234, 139),
        Color32::WHITE,
    ];
    let s = v.clamp(0., 0.999) * 6.;
    let j = s as usize;
    stops[j].lerp_to_gamma(stops[j + 1], s.fract())
}
impl Scope {
    pub fn update(&mut self, ctx: &Context, i: usize, lines: VecDeque<Line>, d: &Display) {
        if lines.is_empty() {
            return;
        }
        for row in lines {
            self.seconds = row.seconds;
            let decay = (-self.seconds * 3. / d.persistence).exp();
            for (v, n) in self.density.iter_mut().zip(row.histogram) {
                *v = *v * decay + n as f32 * (1. - decay);
            }
            self.history.copy_within(..N * (ROWS - 1), N);
            for j in 0..N {
                self.mean[j] = if self.mean[j] < -110. {
                    row.mean[j]
                } else {
                    self.mean[j] * 0.6 + row.mean[j] * 0.4
                };
                self.peak[j] = row.peak[j].max(self.peak[j] - 40. * self.seconds / d.persistence);
                let level = 0.62 * row.mean[j] + 0.38 * row.peak[j];
                let value = (level - d.floor) / (d.ceiling - d.floor);
                self.history[j] = palette((value - 0.35) * d.contrast + 0.35, i);
            }
        }
        if d.phosphor {
            let img = ColorImage {
                size: [N, LEVELS],
                pixels: self
                    .density
                    .iter()
                    .map(|v| COLORS[i].gamma_multiply((0.15 * v.sqrt()).min(0.52)))
                    .collect(),
            };
            if let Some(tex) = &mut self.glow {
                tex.set(img, TextureOptions::LINEAR)
            } else {
                self.glow =
                    Some(ctx.load_texture(format!("density{i}"), img, TextureOptions::LINEAR))
            }
        }
        let img = ColorImage {
            size: [N, ROWS],
            pixels: self.history.clone(),
        };
        if let Some(t) = &mut self.texture {
            t.set(img, TextureOptions::LINEAR)
        } else {
            self.texture =
                Some(ctx.load_texture(format!("waterfall{i}"), img, TextureOptions::LINEAR))
        }
    }

    fn draw(&self, ui: &Ui, r: Rect, i: usize, d: &Display, large: bool) {
        let p = ui.painter_at(r);
        let c = COLORS[i];
        let h = (r.height() - 20.) * if large { 0.46 } else { 0.55 };
        let graph = rect(r.left() + 37., r.top(), r.width() - 47., h);
        let fall = rect(
            graph.left(),
            graph.bottom() + 4.,
            graph.width(),
            r.height() - h - 24.,
        );
        p.rect_filled(graph, 0., rgb(9, 17, 23));
        p.rect_filled(fall, 0., BG);
        // A periodic Hann window has equivalent noise bandwidth 1.5 bins.
        let offset = if d.per_hz {
            10. * (1.5 * BANDS[i].rate() as f32 / N as f32).log10()
        } else {
            0.
        };
        if d.phosphor
            && let Some(tex) = &self.glow
        {
            let uv = rect(
                0.,
                -d.ceiling / LEVELS as f32,
                1.,
                (d.ceiling - d.floor) / LEVELS as f32,
            );
            p.image(tex.id(), graph, uv, Color32::WHITE);
        }
        let y = |v: f32| {
            graph.bottom()
                - (v - d.floor).clamp(0., d.ceiling - d.floor) * graph.height()
                    / (d.ceiling - d.floor)
        };
        let x = |j: usize| graph.left() + j as f32 * graph.width() / (N - 1) as f32;
        for j in 0..=4 {
            let v = d.floor + (d.ceiling - d.floor) * j as f32 / 4.;
            line(
                &p,
                pos2(graph.left(), y(v)),
                pos2(graph.right(), y(v)),
                rgb(28, 43, 52),
            );
            if large || j % 2 == 0 {
                right(
                    &p,
                    graph.left() - 6.,
                    y(v).clamp(graph.top() + 6., graph.bottom() - 6.),
                    format!("{:.0}", v - offset),
                    10.,
                    SOFT,
                );
            }
        }
        let rows = if large { ROWS } else { 86 };
        if let Some(tex) = &self.texture {
            p.image(
                tex.id(),
                fall,
                rect(0., 0., 1., rows as f32 / ROWS as f32),
                Color32::WHITE,
            );
        }
        right(&p, graph.left() - 6., fall.top() + 6., "now", 10., SOFT);
        right(
            &p,
            graph.left() - 6.,
            fall.bottom() - 6.,
            format!("-{:.1}s", rows as f32 * self.seconds),
            10.,
            SOFT,
        );
        for j in 0..=8 {
            let u = j as f32 / 8.;
            let x = graph.left() + u * graph.width();
            line(
                &p,
                pos2(x, graph.top()),
                pos2(x, graph.bottom()),
                if j == 4 {
                    rgb(65, 92, 105)
                } else {
                    rgb(28, 43, 52)
                },
            );
            if j % 2 == 0 {
                let freq = BANDS[i].mhz() as f32 + (u - 0.5) * BANDS[i].rate() as f32 / 1e6;
                p.text(
                    pos2(x, fall.bottom() + 10.),
                    if j == 0 {
                        Align2::LEFT_CENTER
                    } else if j == 8 {
                        Align2::RIGHT_CENTER
                    } else {
                        Align2::CENTER_CENTER
                    },
                    format!("{freq:.3}"),
                    FontId::monospace(10.5),
                    if j == 4 { c } else { SOFT },
                );
            }
        }
        let mut fill = Mesh::default();
        for (j, &mean) in self.mean.iter().enumerate() {
            let at = pos2(x(j), y(mean));
            fill.colored_vertex(at, c.gamma_multiply(0.28));
            fill.colored_vertex(pos2(at.x, graph.bottom()), c.gamma_multiply(0.02));
            if j != 0 {
                let v = j as u32 * 2;
                fill.add_triangle(v - 2, v - 1, v);
                fill.add_triangle(v - 1, v + 1, v);
            }
        }
        p.add(fill);
        if self.texture.is_some() {
            let path = |data: &[f32]| (0..N).map(|j| pos2(x(j), y(data[j]))).collect::<Vec<_>>();
            p.add(Shape::line(
                path(&self.peak),
                Stroke::new(1.0_f32, c.gamma_multiply(0.45)),
            ));
            p.add(Shape::line(
                path(&self.mean),
                Stroke::new(3.0_f32, c.gamma_multiply(0.13)),
            ));
            p.add(Shape::line(path(&self.mean), Stroke::new(1.25_f32, c)));
        }
        if let Some(at) = ui.input(|a| a.pointer.hover_pos())
            && graph.contains(at)
        {
            let j = (((at.x - graph.left()) / graph.width()) * (N - 1) as f32).round() as usize;
            line(&p, pos2(at.x, graph.top()), pos2(at.x, fall.bottom()), INK);
            let freq =
                BANDS[i].mhz() as f32 + (j as f32 / N as f32 - 0.5) * BANDS[i].rate() as f32 / 1e6;
            let box_x = at.x.min(graph.right() - 206.);
            p.rect_filled(rect(box_x, graph.top(), 206., 20.), 2., BG);
            mono(
                &p,
                box_x + 4.,
                graph.top() + 10.,
                format!(
                    "{freq:.4} MHz  {:.1} dBFS/{}",
                    self.mean[j] - offset,
                    if d.per_hz { "Hz" } else { "bin" }
                ),
                11.,
                INK,
            );
        }
    }
}

const GAINS: [i32; 29] = [
    0, 9, 14, 27, 37, 77, 87, 125, 144, 157, 166, 197, 207, 229, 254, 280, 297, 328, 338, 364, 372,
    386, 402, 421, 434, 439, 445, 480, 496,
];
impl App {
    pub fn channel(&mut self, ui: &mut Ui, r: Rect, i: usize, large: bool) {
        let p = panel(ui, r);
        let s = &mut self.signals[i];
        let c = COLORS[i];
        let x = r.left();
        let y = r.top();
        let f = self.engine.feeds[i].lock().unwrap();
        let stats = &f.stats;
        if s.at.elapsed().as_secs_f32() >= 1. {
            s.rate = (stats.packets - s.count) as f32 / s.at.elapsed().as_secs_f32();
            s.count = stats.packets;
            s.at = Instant::now();
        }
        let error = stats.error.clone();
        let (level, clip, valid, candidates, drops) = (
            stats.level,
            stats.clip,
            stats.packets,
            stats.candidates,
            stats.dropped,
        );
        drop(f);
        dot(
            &p,
            pos2(x + 18., y + 21.),
            if error.is_some() {
                AMBER
            } else if s.texture.is_some() {
                c
            } else {
                DIM
            },
        );
        let band = BANDS[i];
        let (modulation, description) = match band {
            Band::Es => (
                "PPM",
                "1090ES means 1090 MHz Extended Squitter. It carries ADS-B reports using pulse-position modulation (PPM). Airscribe decodes DF17 and DF18 frames.",
            ),
            Band::Uat => (
                "CPFSK",
                "UAT means Universal Access Transceiver. This 978 MHz link carries ADS-B reports and ground uplinks using continuous-phase frequency-shift keying (CPFSK).",
            ),
        };
        label(
            &p,
            x + 31.,
            y + 20.,
            format!("{} MHz", band.mhz()),
            21.,
            INK,
        );
        mono(
            &p,
            x + 123.,
            y + 21.,
            format!("{}  /  {modulation}", band.link()),
            11.,
            c,
        );
        ui.interact(
            rect(x + 25., y + 4., 202., 32.),
            ui.id().with(("link", i)),
            Sense::hover(),
        )
        .on_hover_text(description);
        if s.texture.is_some() {
            right(
                &p,
                r.right() - 16.,
                y + 21.,
                format!("{level:.1} dBFS    {:.1} msg/s", s.rate),
                12.,
                SOFT,
            );
        }
        let slot = rect(
            x + 2.,
            y + 41.,
            r.width() - 4.,
            r.height() - if large { 151. } else { 44. },
        );
        s.draw(ui, slot, i, &self.display, large);
        if s.texture.is_none() || error.is_some() {
            let msg = error
                .as_deref()
                .unwrap_or(if self.engine.mode == Mode::Off {
                    "Receiver stopped"
                } else {
                    "Initializing channel…"
                });
            p.text(
                slot.center(),
                Align2::CENTER_CENTER,
                msg,
                FontId::monospace(14.),
                AMBER,
            );
        }
        if large {
            let y = r.bottom() - 104.;
            line(&p, pos2(x + 14., y), pos2(r.right() - 14., y), EDGE);
            mono(
                &p,
                x + 16.,
                y + 17.,
                format!("{valid} valid    {candidates} candidates    {drops} USB drops"),
                12.,
                SOFT,
            );
            right(
                &p,
                r.right() - 16.,
                y + 17.,
                format!("{clip:.3}% clip"),
                12.,
                if clip > 0.05 { AMBER } else { SOFT },
            );
            ui.scope_builder(
                UiBuilder::new().max_rect(rect(x + 16., y + 33., r.width() - 32., 65.)),
                |ui| {
                    if self.engine.mode == Mode::Demo {
                        ui.horizontal(|ui| {
                            ui.add(
                                Slider::new(&mut self.config.attenuation[i], 0. ..=32.)
                                    .suffix(" dB")
                                    .text("Attenuation"),
                            );
                            ui.add(
                                Slider::new(&mut self.config.noise[i], 0.1..=6.).text("Noise ×"),
                            );
                        });
                    } else {
                        ui.add_enabled_ui(self.engine.mode == Mode::Live, |ui| {
                            gain(ui, &mut self.config.tuning[i])
                        });
                    }
                    if i == 1 {
                        ui.add(
                            Slider::new(&mut self.config.tolerance, 0..=5).text("Sync bit errors"),
                        );
                    } else {
                        ui.label("DF17 / DF18     •     112 bits     •     CRC-24");
                    }
                },
            );
        }
    }
    pub fn analysis(&mut self, ui: &mut Ui, r: Rect) {
        let w = (r.width() - 12.) / 2.;
        for i in 0..2 {
            self.channel(
                ui,
                rect(
                    r.left() + i as f32 * (w + 12.),
                    r.top(),
                    w,
                    r.height() - 98.,
                ),
                i,
                true,
            )
        }
        let bar = rect(r.left(), r.bottom() - 86., r.width(), 86.);
        let p = panel(ui, bar);
        label(
            &p,
            bar.left() + 16.,
            bar.top() + 19.,
            "Spectrum controls",
            18.,
            INK,
        );
        mono(
            &p,
            bar.left() + 176.,
            bar.top() + 20.,
            "512 BIN HANN    /    MEAN + DECAYING PEAK",
            11.,
            SOFT,
        );
        if button(
            ui,
            rect(bar.right() - 303., bar.top() + 10., 98., 25.),
            "Phosphor",
            self.display.phosphor,
        ) {
            self.display.phosphor = !self.display.phosphor
        }
        if button(
            ui,
            rect(bar.right() - 196., bar.top() + 10., 100., 25.),
            if self.display.per_hz {
                "dBFS / Hz"
            } else {
                "dBFS / bin"
            },
            self.display.per_hz,
        ) {
            self.display.per_hz = !self.display.per_hz
        }
        if button(
            ui,
            rect(bar.right() - 86., bar.top() + 10., 70., 25.),
            "Reset",
            false,
        ) {
            self.display = Default::default()
        }
        let d = &mut self.display;
        ui.scope_builder(
            UiBuilder::new().max_rect(bar.shrink2(vec2(15., 7.))),
            |ui| {
                ui.add_space(37.);
                ui.columns(4, |cols| {
                    cols[0].add(Slider::new(&mut d.persistence, 0.1..=6.).text("40 dB decay (s)"));
                    cols[1].add(Slider::new(&mut d.floor, -110. ..=-60.).text("Floor (bin)"));
                    cols[2].add(Slider::new(&mut d.ceiling, -50. ..=0.).text("Top (bin)"));
                    cols[3].add(Slider::new(&mut d.contrast, 0.3..=3.).text("Contrast"));
                });
            },
        );
    }

    pub fn receiver(&mut self, ctx: &Context) {
        let mut open = true;
        let mut action = None;
        Window::new("Receivers")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(500.)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = vec2(10., 10.);
                ui.label("Two independent RTL-SDRs   /   SAWbird+ ADS-B");
                ui.horizontal(|ui| {
                    ui.label("Device order");
                    ui.selectable_value(&mut self.config.order, Order::Auto, "Auto");
                    ui.selectable_value(&mut self.config.order, Order::Normal, "#0 on 1090 MHz");
                    ui.selectable_value(&mut self.config.order, Order::Swap, "#1 on 1090 MHz");
                });
                ui.label(
                    "Order applies on start. Auto probes both paths when both bias tees are on.",
                );
                ui.colored_label(
                    AMBER,
                    "Bias tee supplies DC to the coax. Use only with compatible, unpowered loads.",
                );
                for (i, band) in BANDS.iter().enumerate() {
                    ui.separator();
                    let t = &mut self.config.tuning[i];
                    ui.horizontal(|ui| {
                        ui.colored_label(
                            COLORS[i],
                            format!("{}  ·  {} MHz", band.link(), band.mhz()),
                        );
                        ui.checkbox(&mut t.bias, "Bias tee");
                        let f = self.engine.feeds[i].lock().unwrap();
                        let s = &f.stats;
                        if let Some(id) = s.device {
                            ui.label(format!("RTL #{id}"));
                        }
                        if let Some(e) = &s.error {
                            ui.colored_label(AMBER, e);
                        } else if s.actual.is_some() {
                            ui.label(format!("{:.3} MS/s   {:.3}% clip", s.rate, s.clip));
                        }
                    });
                    gain(ui, t);
                }
                ui.separator();
                ui.label(
                    "Gain, correction and bias changes apply immediately during live reception.",
                );
                ui.horizontal(|ui| {
                    if ui.button("Start / restart live").clicked() {
                        action = Some(Mode::Live)
                    }
                    if ui.button("Simulation").clicked() {
                        action = Some(Mode::Demo)
                    }
                    if ui.button("Stop & power down").clicked() {
                        action = Some(Mode::Off)
                    }
                });
            });
        self.receiver_open = open;
        if let Some(mode) = action {
            self.restart(mode)
        }
    }
}
fn gain(ui: &mut Ui, t: &mut crate::rtl::Tuning) {
    ui.horizontal(|ui| {
        let mut index = GAINS.iter().position(|g| *g == t.gain).unwrap_or(0);
        ui.label("Gain");
        ui.add(Slider::new(&mut index, 0..=GAINS.len() - 1).show_value(false));
        t.gain = GAINS[index];
        ui.monospace(format!("{:4.1} dB", t.gain as f32 / 10.));
        ui.add_space(8.);
        ui.add(Slider::new(&mut t.ppm, -50..=50).suffix(" ppm"));
    });
}
