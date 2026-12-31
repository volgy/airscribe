mod guide;
mod lesson;
mod map;
mod packets;
mod preferences;
mod receiver;
mod signal;
mod theme;

use theme::*;

use crate::{
    decode::*,
    dsp::{N, utc},
    engine::*,
    sim::HOME,
    traffic::*,
};
use eframe::egui::{self, *};
use std::time::{Duration, Instant};

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}
fn line(p: &Painter, a: Pos2, b: Pos2, c: Color32) {
    p.line_segment([a, b], Stroke::new(1.0_f32, c));
}
fn label(p: &Painter, x: f32, y: f32, s: impl ToString, size: f32, c: Color32) {
    p.text(
        pos2(x, y),
        Align2::LEFT_CENTER,
        s,
        FontId::proportional(size),
        c,
    );
}
fn mono(p: &Painter, x: f32, y: f32, s: impl ToString, size: f32, c: Color32) {
    p.text(
        pos2(x, y),
        Align2::LEFT_CENTER,
        s,
        FontId::monospace(size),
        c,
    );
}
fn right(p: &Painter, x: f32, y: f32, s: impl ToString, size: f32, c: Color32) {
    p.text(
        pos2(x, y),
        Align2::RIGHT_CENTER,
        s,
        FontId::monospace(size),
        c,
    );
}
fn dot(p: &Painter, at: Pos2, c: Color32) {
    p.circle_filled(at, 6., c.gamma_multiply(0.12));
    p.circle_filled(at, 3., c);
}
fn panel(ui: &Ui, r: Rect) -> Painter {
    let p = ui.painter_at(r);
    p.rect_filled(r, 6., PANEL);
    p.rect_stroke(r, 6., (1., EDGE), StrokeKind::Inside);
    p
}
fn hit(ui: &Ui, r: Rect, name: impl std::hash::Hash) -> Response {
    ui.interact(r, ui.id().with(name), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand)
}
fn button(ui: &Ui, r: Rect, s: &str, active: bool) -> bool {
    accented_button(ui, r, s, active, None)
}

fn accented_button(ui: &Ui, r: Rect, s: &str, active: bool, accent: Option<Color32>) -> bool {
    let res = hit(ui, r, (s, r.left() as i32, r.top() as i32));
    let p = ui.painter();
    let hot = res.hovered() || res.has_focus();
    let radius = BUTTON_RADIUS.min((r.height() / 2.) as u8);
    let pressed = active || res.is_pointer_button_down_on();
    let (fill, fg) = match accent {
        Some(c) if pressed => (c, BG),
        Some(c) => (if hot { HOVER } else { tint(c) }, c),
        None => (
            if pressed {
                SELECTED
            } else if hot {
                HOVER
            } else {
                CONTROL
            },
            if hot || active { FOCUS } else { INK },
        ),
    };
    p.rect_filled(r, radius, fill);
    if res.has_focus() || (active && hot) {
        p.rect_stroke(r, radius, (1., REFERENCE), StrokeKind::Inside);
    }
    p.text(
        r.center(),
        Align2::CENTER_CENTER,
        s,
        FontId::proportional(14.),
        fg,
    );
    res.clicked()
}
fn clock(ms: u64) -> String {
    format!(
        "{:02}:{:02}:{:02}",
        ms / 3600000 % 24,
        ms / 60000 % 60,
        ms / 1000 % 60
    )
}
fn number(v: Option<i32>) -> String {
    v.map(|x| x.to_string()).unwrap_or_else(|| "—".into())
}

struct App {
    engine: Engine,
    config: Settings,
    traffic: Traffic,
    map: map::Map,
    preferences: preferences::Preferences,
    preferences_error: Option<String>,
    signals: [signal::Scope; 2],
    display: signal::Display,
    page: usize,
    guide: guide::Guide,
    receiver_draft: Option<receiver::Chooser>,
    filter: usize,
    byte: usize,
    lesson: lesson::Lesson,
    frame_start: Instant,
    frames: usize,
    fps: f32,
    duration: Option<f32>,
    started: Instant,
    latency: f32,
    log_scroll: usize,
    snapshot: Vec<Packet>,
    table_scroll: usize,
}

pub fn run(mode: Mode, config: Settings, duration: Option<f32>) -> eframe::Result {
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../../assets/icon.png"))
        .expect("invalid embedded Airscribe icon");
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_icon(icon)
            .with_inner_size([1440., 910.])
            .with_min_inner_size([1080., 720.]),
        ..Default::default()
    };
    eframe::run_native(
        "Airscribe  /  ADS-B receiver",
        options,
        Box::new(move |cc| {
            let mut fonts = FontDefinitions::default();
            fonts.families.insert(
                guide::reading_family(),
                fonts.families[&FontFamily::Proportional].clone(),
            );
            for (name, bytes, family) in [
                (
                    "Barlow",
                    &include_bytes!("../../assets/Barlow.ttf")[..],
                    FontFamily::Proportional,
                ),
                (
                    "Plex",
                    &include_bytes!("../../assets/Plex.ttf")[..],
                    FontFamily::Monospace,
                ),
            ] {
                fonts
                    .font_data
                    .insert(name.into(), FontData::from_static(bytes).into());
                fonts
                    .families
                    .get_mut(&family)
                    .unwrap()
                    .insert(0, name.into());
            }
            cc.egui_ctx.set_fonts(fonts);
            theme::apply(&cc.egui_ctx);
            let mut app = App::new(mode, config, duration);
            match preferences::Preferences::load() {
                Ok(prefs) => {
                    if let Some(map) = &prefs.map {
                        app.map.restore(map);
                    }
                    app.guide.zoom = prefs.guide_zoom;
                    app.preferences = prefs;
                }
                Err(e) => {
                    app.preferences_error =
                        Some(format!("Could not load settings. Using defaults. {e}"))
                }
            }
            Ok(Box::new(app))
        }),
    )
}
impl App {
    fn new(mode: Mode, config: Settings, duration: Option<f32>) -> Self {
        Self {
            engine: Engine::start(mode, config),
            config,
            traffic: Traffic::default(),
            map: map::Map::new(mode),
            preferences: Default::default(),
            preferences_error: None,
            signals: Default::default(),
            display: Default::default(),
            page: 0,
            guide: Default::default(),
            receiver_draft: (mode == Mode::Off).then(|| receiver::Chooser::new(config)),
            filter: 0,
            byte: 0,
            lesson: Default::default(),
            frame_start: Instant::now(),
            frames: 0,
            fps: 0.,
            duration,
            started: Instant::now(),
            latency: 0.,
            snapshot: vec![],
            log_scroll: 0,
            table_scroll: 0,
        }
    }
    fn restart(&mut self, mode: Mode) {
        self.engine = Engine::start(Mode::Off, self.config);
        self.traffic = Traffic::default();
        self.signals = Default::default();
        self.engine = Engine::start(mode, self.config);
        self.map.reset(mode);
        self.receiver_draft = None;
        self.filter = 0;
        self.table_scroll = 0;
        self.log_scroll = 0;
        self.snapshot.clear();
        self.lesson = Default::default();
        self.byte = 0;
    }
    fn drain(&mut self, ctx: &Context) {
        let mut incoming = vec![];
        for &i in self.engine.links.indices() {
            let (lines, packets) = {
                let mut f = self.engine.feeds[i].lock().unwrap();
                (std::mem::take(&mut f.lines), std::mem::take(&mut f.packets))
            };
            self.signals[i].update(ctx, i, lines, &self.display);
            incoming.extend(packets);
        }
        incoming.sort_by_key(|p| p.at);
        for packet in incoming {
            self.traffic.push(packet);
        }
        self.traffic.expire();
        self.map.auto(&self.traffic);
    }
    fn header(&mut self, ui: &Ui, r: Rect) {
        let p = ui.painter();
        let y = r.center().y;
        p.rect_filled(r, 0., PANEL);
        line(p, r.left_bottom(), r.right_bottom(), EDGE);
        let center = pos2(35., y);
        for i in 0..3 {
            let t = center + vec2(0., i as f32 * 7. - 11.);
            let w = 16. - i as f32 * 3.;
            for sign in [-1., 1.] {
                p.line_segment([t, t + vec2(w * sign, 7.)], Stroke::new(3.5_f32, BRAND));
            }
        }
        label(p, 63., y - 1., "AIRSCRIBE", 25., INK);
        line(p, pos2(184., y - 13.), pos2(184., y + 13.), EDGE);
        for (i, name) in ["Overview", "RF analysis", "Packet lab", "Field guide"]
            .iter()
            .enumerate()
        {
            let x = 200. + 107. * i as f32;
            let area = rect(x, r.top(), 103., r.height());
            let res = hit(ui, area, name);
            if res.clicked() {
                if i == 3 {
                    self.guide.dock(self.page);
                }
                self.page = i;
                self.snapshot.clear();
                self.log_scroll = 0;
            }
            let active = self.page == i;
            p.text(
                area.center(),
                Align2::CENTER_CENTER,
                name,
                FontId::proportional(17.),
                if active {
                    FOCUS
                } else if res.hovered() {
                    INK
                } else {
                    SOFT
                },
            );
            if active {
                p.rect_filled(rect(x + 8., r.bottom() - 2., 87., 2.), 0., FOCUS);
            }
        }
        let x = r.right();
        right(p, x - 277., y, format!("{} UTC", clock(utc())), 13., SOFT);
        let c = source_color(self.engine.mode);
        let name = match self.engine.mode {
            Mode::Demo => "SIMULATION",
            Mode::Live => "LIVE SDR",
            Mode::Off => "STOPPED",
        };
        dot(p, pos2(x - 249., y), c);
        mono(p, x - 237., y, name, 12., c);
        if button(
            ui,
            rect(x - 135., y - 16., 118., 32.),
            "Receivers",
            self.receiver_draft.is_some(),
        ) {
            self.receiver_draft = Some(receiver::Chooser::new(self.config));
        }
    }

    fn dashboard(&mut self, ui: &mut Ui, r: Rect) {
        let gap = 12.;
        let left = (r.width() * 0.56).round();
        let top = (r.height() * 0.66).min(r.height() - 211.).round();
        let x = r.left() + left + gap;
        let width = r.right() - x;
        let y = r.top() + gap + top;
        self.map.draw(
            ui,
            rect(r.left(), r.top(), left, top),
            &mut self.traffic,
            self.filter,
            self.engine.links,
        );
        self.table(ui, rect(r.left(), y, left, r.bottom() - y));
        let channels = self.engine.links.indices();
        let h = (top + gap) / channels.len() as f32 - gap;
        for (row, &i) in channels.iter().enumerate() {
            self.channel(
                ui,
                rect(x, r.top() + row as f32 * (h + gap), width, h),
                i,
                false,
            );
        }
        self.inspector(ui, rect(x, y, width, r.bottom() - y));
    }

    fn footer(&self, ui: &Ui, r: Rect) {
        let p = ui.painter();
        line(p, r.left_top(), r.right_top(), EDGE);
        let y = r.center().y;
        let mut x = 18.;
        for &i in self.engine.links.indices() {
            let f = self.engine.feeds[i].lock().unwrap();
            let s = &f.stats;
            let source = match (self.engine.mode, s.device) {
                (Mode::Live, Some(id)) => format!("RTL #{id}"),
                (Mode::Live, None) => "START".to_owned(),
                (Mode::Demo, _) => "SIM".to_owned(),
                _ => "OFF".to_owned(),
            };
            let (state, status_color) = if s.error.is_some() {
                ("ERROR", FAULT)
            } else if s.actual.is_some_and(|a| a.bias) {
                ("BIAS ON", INK)
            } else if s.actual.is_some() {
                ("BIAS OFF", SOFT)
            } else {
                ("", SOFT)
            };
            mono(p, x, y, format!("{} MHz", BANDS[i].mhz()), 11., LINKS[i]);
            mono(p, x + 65., y, source, 11., source_color(self.engine.mode));
            mono(p, x + 119., y, format!("{:.3} MS/s", s.rate), 11., SOFT);
            mono(p, x + 200., y, state, 11., status_color);
            x += 263.;
        }
        right(
            p,
            r.right() - 17.,
            y,
            format!(
                "{} FRAMES     {} TRACKS     {:.1} ms UI     {:.0} FPS",
                self.traffic.total,
                self.traffic.tracks.len(),
                self.latency,
                self.fps
            ),
            11.,
            SOFT,
        );
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        let start = Instant::now();
        if crate::interrupted() {
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        self.drain(ctx);
        self.frames += 1;
        if self.frame_start.elapsed().as_secs_f32() >= 1. {
            self.fps = self.frames as f32 / self.frame_start.elapsed().as_secs_f32();
            self.frames = 0;
            self.frame_start = Instant::now();
            if self.duration.is_some() {
                eprintln!(
                    "UI {:.1} fps, {:.2} ms/update, {} frames received, {} tracks, {} positioned",
                    self.fps,
                    self.latency,
                    self.traffic.total,
                    self.traffic.tracks.len(),
                    self.traffic
                        .tracks
                        .values()
                        .filter(|t| t.data.pos.is_some())
                        .count()
                );
            }
        }
        if self
            .duration
            .is_some_and(|s| self.started.elapsed().as_secs_f32() >= s)
        {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Space))
            && self.receiver_draft.is_none()
            && !self.map.dialog_open()
            && self.page != 3
            && !ctx.wants_keyboard_input()
        {
            self.hold()
        }
        CentralPanel::default()
            .frame(Frame::NONE.fill(BG))
            .show(ctx, |ui| {
                let r = ui.max_rect();
                self.header(ui, rect(0., 0., r.width(), 60.));
                let body = rect(14., 73., r.width() - 28., r.height() - 114.);
                match self.page {
                    0 => self.dashboard(ui, body),
                    1 => self.analysis(ui, body),
                    2 => self.lab(ui, body),
                    _ => self.read_guide(ui, body),
                }
                self.footer(ui, rect(0., r.height() - 29., r.width(), 29.));
            });
        self.guide_window(ctx);
        let applied = self.map.settings(ctx);
        if applied.is_some() || self.guide.zoom != self.preferences.guide_zoom {
            if let Some(map) = applied {
                self.preferences.map = Some(map);
            }
            self.preferences.guide_zoom = self.guide.zoom;
            self.preferences_error =
                self.preferences.save().err().map(|e| {
                    format!("Settings changed for this session only. Could not save. {e}")
                });
        }
        if let Some(error) = &self.preferences_error {
            let dismiss = Window::new("Airscribe settings")
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.set_width(380.);
                    ui.colored_label(CAUTION, error);
                    ui.button("Dismiss").clicked()
                });
            if dismiss.is_some_and(|r| r.inner == Some(true)) {
                self.preferences_error = None;
            }
        }
        if self.receiver_draft.is_some() {
            self.receiver(ctx)
        }
        *self.engine.settings.lock().unwrap() = self.config;
        self.latency = 0.92 * self.latency + 0.08 * start.elapsed().as_secs_f32() * 1000.;
        ctx.request_repaint_after(Duration::from_millis(12));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{dsp::Demod, sim::Sim};
    #[test]
    fn lab_traces_a_field_and_tests_an_error_without_mutating_the_capture() {
        let ctx = Context::default();
        theme::apply(&ctx);
        let mut app = App::new(Mode::Off, Settings::default(), None);
        let mut samples = vec![rustfft::num_complex::Complex32::default(); 16384];
        Sim::new().fill(Band::Es, 0., &mut samples);
        Demod::new(Band::Es).push(&samples, |p| app.traffic.push(p));
        let original = app.traffic.current().unwrap().raw.clone();
        let frame = |events, app: &mut App| {
            let input = RawInput {
                screen_rect: Some(rect(0., 0., 900., 850.)),
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                CentralPanel::default().show(ctx, |ui| app.teach(ui, rect(10., 10., 880., 830.)));
            });
        };
        frame(vec![], &mut app);
        let click = |pos, app: &mut App| {
            for pressed in [true, false] {
                frame(
                    vec![
                        Event::PointerMoved(pos),
                        Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::NONE,
                        },
                    ],
                    app,
                );
            }
        };
        click(pos2(75., 320.), &mut app);
        assert_eq!(app.lesson.flip, Some(0));
        assert_eq!(app.traffic.held.as_ref().unwrap().raw, original);
        click(pos2(835., 414.), &mut app);
        assert_eq!(app.lesson.flip, None);
        click(pos2(140., 564.), &mut app);
        assert_eq!(app.lesson.field, Some((8, 24)));
        assert_eq!(app.byte, 1);
        // Keep tracing the same address until we move outside its three bytes.
        for byte in 2..=4 {
            click(pos2(858., 98.), &mut app);
            assert_eq!(app.byte, byte);
            assert_eq!(app.lesson.field, (byte <= 3).then_some((8, 24)));
        }
    }
}
