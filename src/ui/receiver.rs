use super::*;
use crate::{
    gain::{GAINS, GainMode},
    rtl::{self, Tuning},
};
use std::{sync::mpsc, thread};

#[derive(Hash)]
enum Scan {
    Idle,
    Found(u32),
    Failed(String),
}

// The chooser owns both ends on the UI side. Dropping it wakes the worker
// immediately, or lets an in-flight descriptor count finish without blocking UI.
struct UsbWatch {
    refresh: mpsc::SyncSender<()>,
    updates: mpsc::Receiver<Result<u32, String>>,
}

impl UsbWatch {
    fn start(
        interval: Duration,
        mut count: impl FnMut() -> Result<u32, String> + Send + 'static,
    ) -> Self {
        let (refresh, requests) = mpsc::sync_channel(1);
        let (tx, updates) = mpsc::sync_channel(1);
        thread::spawn(move || {
            while tx.send(count()).is_ok() {
                if let Err(mpsc::RecvTimeoutError::Disconnected) = requests.recv_timeout(interval) {
                    break;
                }
            }
        });
        Self { refresh, updates }
    }
}

type Slots = [Option<u32>; 2];

pub(super) struct Chooser {
    draft: Settings,
    scan: Scan,
    watch: Option<UsbWatch>,
    usb_changed: bool,
    manual: Option<Slots>,
    editing_live: bool,
}

impl Chooser {
    pub(super) fn new(draft: Settings) -> Self {
        let manual = draft.assignment.manual_devices();
        Self {
            draft,
            scan: Scan::Idle,
            watch: None,
            usb_changed: false,
            manual,
            editing_live: false,
        }
    }

    fn poll_usb(&mut self) {
        if matches!(self.scan, Scan::Idle) && self.watch.is_none() {
            self.watch = Some(UsbWatch::start(Duration::from_secs(1), rtl::device_count));
        }
        let Some(watch) = &self.watch else { return };
        match watch.updates.try_recv() {
            Ok(Ok(n)) => {
                if let Scan::Found(previous) = self.scan
                    && previous > 0
                    && n != previous
                {
                    self.usb_changed = true;
                }
                self.scan = Scan::Found(n);
            }
            Ok(Err(error)) => self.scan = Scan::Failed(error),
            Err(mpsc::TryRecvError::Empty) => {}
            Err(mpsc::TryRecvError::Disconnected) => {
                self.scan = Scan::Failed("USB scan failed".into());
                self.watch = None;
            }
        }
    }

    // Only a complete, currently detected mapping may start reception.
    fn assignment(&self) -> Option<Assignment> {
        let Scan::Found(n) = self.scan else {
            return None;
        };
        match self.manual {
            None if n == 1 => Some(Assignment::Single(Band::Es, 0)),
            None if n == 2 => Some(Assignment::Auto),
            Some([Some(a), Some(b)]) if a < n && b < n && a != b => Some(Assignment::Pair([a, b])),
            Some([Some(a), None]) if a < n => Some(Assignment::Single(Band::Es, a)),
            Some([None, Some(b)]) if b < n => Some(Assignment::Single(Band::Uat, b)),
            _ => None,
        }
    }

    fn assign(&mut self, i: usize, selected: Option<u32>) {
        let slots = self.manual.get_or_insert([None; 2]);
        if selected.is_some() && slots[1 - i] == selected {
            slots.swap(0, 1);
            // Power goes to the same physical inputs after swapping links.
            let [es, uat] = &mut self.draft.tuning;
            std::mem::swap(&mut es.bias, &mut uat.bias);
        } else {
            slots[i] = selected;
        }
    }

    fn controls(&mut self, ui: &mut Ui, app: &mut App) -> (Option<Mode>, bool) {
        let active = app.engine.mode;
        let mut action = None;
        let mut close = false;
        ui.set_width(642.);
        ui.spacing_mut().item_spacing = vec2(10., 10.);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("AIRSCRIBE    /    RECEIVERS")
                    .monospace()
                    .size(13.)
                    .color(SOFT),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                close = ui.button("Close").clicked();
            });
        });
        ui.label(
            RichText::new(if active == Mode::Off {
                "Choose a source"
            } else {
                "Receiver settings"
            })
            .size(30.),
        );
        let assignment = self.assignment();
        ui.horizontal(|ui| {
            let live = match assignment {
                Some(Assignment::Single(Band::Es, _)) => "RTL-SDR   /   1090 MHz",
                Some(Assignment::Single(Band::Uat, _)) => "RTL-SDR   /   978 MHz",
                Some(_) => "Dual RTL-SDR   /   1090 + 978 MHz",
                None => match self.scan {
                    Scan::Found(0) | Scan::Failed(_) => "No receiver detected",
                    Scan::Found(_) => "Select a receiver below",
                    _ => "Checking USB…",
                },
            };
            // A press begun before a USB change must not start a different setup.
            if ui
                .push_id(("start-live", &self.scan), |ui| {
                    source(ui, Mode::Live, active, live, assignment.is_some())
                })
                .inner
            {
                action = Some(Mode::Live);
            }
            if source(
                ui,
                Mode::Demo,
                active,
                "Generated I/Q   /   No USB required",
                true,
            ) {
                action = Some(Mode::Demo);
            }
        });
        ui.horizontal(|ui| {
            let status = match &self.scan {
                Scan::Idle => "Scanning USB…".to_owned(),
                Scan::Found(0) => "No RTL-SDRs detected".to_owned(),
                Scan::Found(1) => "1 RTL-SDR detected".to_owned(),
                Scan::Found(n) => format!("{n} RTL-SDRs detected"),
                Scan::Failed(e) => e.clone(),
            };
            ui.colored_label(SOFT, status);
            if ui
                .add_enabled(
                    matches!(self.scan, Scan::Found(_) | Scan::Failed(_)),
                    Button::new("Rescan"),
                )
                .on_hover_text("USB updates automatically every second. Click to check now.")
                .clicked()
            {
                if let Some(watch) = &self.watch {
                    let _ = watch.refresh.try_send(());
                } else {
                    self.scan = Scan::Idle;
                }
            }
            if self.usb_changed && matches!(self.scan, Scan::Found(1..)) {
                ui.colored_label(CAUTION, "Check assignment and bias")
                    .on_hover_text("USB devices changed. RTL numbers may have changed too.");
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let title = |links| match links {
                    Links::Both => RichText::new("Both links"),
                    Links::Only(Band::Es) => RichText::new("1090ES only").color(ES),
                    Links::Only(Band::Uat) => RichText::new("UAT only").color(UAT),
                };
                ComboBox::from_id_salt("sim_links")
                    .width(117.)
                    .selected_text(title(self.draft.simulation))
                    .show_ui(ui, |ui| {
                        for links in [Links::Both, Links::Only(Band::Es), Links::Only(Band::Uat)] {
                            ui.selectable_value(&mut self.draft.simulation, links, title(links));
                        }
                    });
                ui.label("Simulate");
            });
        });
        match self.scan {
            Scan::Found(0) | Scan::Failed(_) => {
                ui.separator();
                ui.colored_label(
                    SOFT,
                    if matches!(self.scan, Scan::Failed(_)) {
                        "Check the librtlsdr installation. Airscribe will retry automatically."
                    } else {
                        "Connect an RTL-SDR to enable Live. This dialog updates automatically."
                    },
                );
                self.editing_live = false;
            }
            Scan::Found(n) => self.live_controls(ui, app, n),
            _ => self.editing_live = false,
        }
        if active != Mode::Off {
            ui.separator();
            if ui.button("Stop & power down").clicked() {
                action = Some(Mode::Off);
            }
        }
        (action, close)
    }

    fn assignment_controls(&mut self, ui: &mut Ui, app: &mut App, n: u32) {
        ui.separator();
        let running = app.engine.mode == Mode::Live;
        ui.horizontal(|ui| {
            if n == 1 {
                ui.label("RTL #0");
                for (i, band) in BANDS.into_iter().enumerate() {
                    let area = ui.allocate_space(vec2(88., 26.)).1;
                    if accented_button(
                        ui,
                        area,
                        band.link(),
                        self.assignment() == Some(Assignment::Single(band, 0)),
                        Some(LINKS[i]),
                    ) {
                        self.manual = self.assignment().and_then(Assignment::manual_devices);
                        self.assign(i, Some(0));
                    }
                }
            } else if n == 2 {
                ui.label("Assignment");
                if ui
                    .selectable_label(self.manual.is_none(), "Automatic")
                    .clicked()
                {
                    // With mixed bias, automatic assignment uses index order.
                    if self
                        .manual
                        .is_some_and(|slots| slots[0] == Some(1) || slots[1] == Some(0))
                    {
                        let [es, uat] = &mut self.draft.tuning;
                        std::mem::swap(&mut es.bias, &mut uat.bias);
                    }
                    self.manual = None;
                }
                if ui
                    .selectable_label(self.manual.is_some(), "Manual")
                    .clicked()
                    && self.manual.is_none()
                {
                    // Start manual editing from the actual result of the live probe.
                    let ids = app
                        .engine
                        .feeds
                        .each_ref()
                        .map(|f| f.lock().unwrap().stats.device);
                    self.manual = Some(if running && ids.iter().all(Option::is_some) {
                        ids
                    } else {
                        [Some(0), Some(1)]
                    });
                }
            } else {
                ui.label("Assign receivers");
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let hint = if running && self.assignment() == Some(app.config.assignment) {
                    "Gain, correction and bias apply immediately"
                } else if running {
                    "Changes apply on Restart Live"
                } else {
                    "Settings apply on Start Live"
                };
                ui.colored_label(SOFT, hint);
            });
        });
        let automatic = n == 2 && self.manual.is_none();
        if automatic {
            ui.colored_label(
                SOFT,
                if self.draft.tuning.iter().all(|t| t.bias) {
                    "Automatic assignment requires band-specific filters, such as those in a dual SAWbird."
                } else {
                    "With either bias tee off, the next start uses #0 for 1090 MHz and #1 for 978 MHz."
                },
            );
        } else if self.assignment().is_none() {
            ui.colored_label(
                SOFT,
                if n == 1 {
                    "Previous assignment unavailable. Choose a link for RTL #0."
                } else {
                    "Select a detected radio for each link you want to receive."
                },
            );
        }
    }

    fn device_picker(&mut self, ui: &mut Ui, i: usize, n: u32, slots: Slots) {
        let caption = match slots[i] {
            Some(id) if id < n => format!("RTL #{id}"),
            Some(id) => format!("#{id} missing"),
            None => "Disabled".to_owned(),
        };
        ComboBox::from_id_salt(("radio", i))
            .selected_text(caption)
            .width(126.)
            .show_ui(ui, |ui| {
                if ui
                    .selectable_label(slots[i].is_none(), "Disabled")
                    .clicked()
                {
                    self.assign(i, None);
                }
                for id in 0..n {
                    let suffix = if slots[1 - i] == Some(id) {
                        if slots[i].is_some() {
                            "  ·  swap"
                        } else {
                            "  ·  move"
                        }
                    } else {
                        ""
                    };
                    if ui
                        .selectable_label(slots[i] == Some(id), format!("RTL #{id}{suffix}"))
                        .clicked()
                    {
                        self.assign(i, Some(id));
                    }
                }
            });
    }

    fn live_controls(&mut self, ui: &mut Ui, app: &mut App, n: u32) {
        self.assignment_controls(ui, app, n);
        let automatic = n == 2 && self.manual.is_none();
        let running = app.engine.mode == Mode::Live;
        let current = running && self.assignment() == Some(app.config.assignment);
        if current && !self.editing_live {
            self.draft.tuning = app.config.tuning;
        }
        self.editing_live = current;
        for i in 0..2 {
            let slots = self.manual.unwrap_or([None; 2]);
            let enabled = if n == 1 {
                self.assignment() == Some(Assignment::Single(BANDS[i], 0))
            } else {
                automatic || slots[i].is_some_and(|id| id < n)
            };
            if n == 1 && !enabled {
                continue;
            }
            ui.separator();
            let (device, actual, clip, error) = if current {
                let f = app.engine.feeds[i].lock().unwrap();
                let s = &f.stats;
                (s.device, s.actual, s.clip, s.error.clone())
            } else {
                (None, None, 0., None)
            };
            ui.horizontal(|ui| {
                let band = BANDS[i];
                let title = ui.allocate_space(vec2(144., 24.)).1;
                label(
                    ui.painter(),
                    title.left(),
                    title.center().y,
                    band.link(),
                    18.,
                    if enabled { LINKS[i] } else { DIM },
                );
                label(
                    ui.painter(),
                    title.left() + 63.,
                    title.center().y,
                    format!("/   {} MHz", band.mhz()),
                    18.,
                    if enabled { INK } else { SOFT },
                );
                if n > 1 && !automatic {
                    self.device_picker(ui, i, n, slots);
                } else if automatic && let Some(id) = device {
                    ui.monospace(format!("RTL #{id}"));
                }
                if actual.is_some() {
                    ui.colored_label(
                        if clip >= 0.05 { CAUTION } else { SOFT },
                        format!("{clip:.3}% clip"),
                    );
                }
                if enabled {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        bias(ui, &mut self.draft.tuning[i].bias);
                    });
                }
            });
            if enabled {
                ui.push_id(i, |ui| gain(ui, &mut self.draft.tuning[i], actual));
            }
            if let Some(e) = error {
                ui.colored_label(FAULT, e);
            }
        }
        if current && self.assignment() == Some(app.config.assignment) {
            app.config.tuning = self.draft.tuning;
        }
    }
}
impl App {
    pub(super) fn receiver(&mut self, ctx: &Context) {
        let mut chooser = self.receiver_draft.take().unwrap();
        chooser.poll_usb();
        let id = Id::new("receivers");
        let top = (ctx.screen_rect().height() * 0.5 - 285.).max(8.);
        let modal = Modal::new(id)
            .area(Modal::default_area(id).anchor(Align2::CENTER_TOP, vec2(0., top)))
            .backdrop_color(Color32::from_black_alpha(184))
            .frame(
                Frame::NONE
                    .fill(PANEL)
                    .stroke((1., EDGE))
                    .corner_radius(10.)
                    .inner_margin(24),
            )
            .show(ctx, |ui| chooser.controls(ui, self));
        let (action, close) = modal.inner;
        if let Some(assignment) = chooser.assignment() {
            chooser.draft.assignment = assignment;
        }
        if let Some(mode) = action {
            if mode != Mode::Off {
                self.config = chooser.draft;
            }
            self.restart(mode);
        } else if close || modal.should_close() {
            if self.engine.mode == Mode::Off {
                self.config = chooser.draft;
                self.engine.links = self.config.links(Mode::Off);
            }
        } else {
            self.receiver_draft = Some(chooser);
        }
    }
}

fn bias(ui: &mut Ui, enabled: &mut bool) {
    let visuals = &mut ui.visuals_mut().widgets;
    for style in [
        &mut visuals.inactive,
        &mut visuals.hovered,
        &mut visuals.active,
    ] {
        style.corner_radius = CornerRadius::same(4);
        style.bg_stroke = Stroke::new(1_f32, SOFT);
    }
    ui.checkbox(enabled,"Bias tee · DC on coax")
        .on_hover_text("Enable only for a compatible, unpowered load. Disable for a passive antenna or external power.");
}

fn source(ui: &mut Ui, mode: Mode, active: Mode, description: &str, enabled: bool) -> bool {
    let color = if enabled { source_color(mode) } else { DIM };
    let caption = if mode == Mode::Live {
        "Live"
    } else {
        "Simulation"
    };
    let (r, res) = ui.allocate_exact_size(
        vec2(316., 88.),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let res = if enabled {
        res.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        res
    };
    let p = ui.painter();
    let hot = enabled && (res.hovered() || res.has_focus());
    p.rect_filled(
        r,
        12.,
        if hot {
            HOVER
        } else if enabled {
            CONTROL
        } else {
            BG
        },
    );
    p.rect_stroke(
        r,
        12.,
        (1., if hot { color } else { EDGE }),
        StrokeKind::Inside,
    );
    let x = r.left() + 18.;
    let y = r.top();
    let verb = if mode == active { "Restart" } else { "Start" };
    label(p, x, y + 29., format!("{verb} {caption}"), 24., color);
    label(p, x, y + 61., description, 16., SOFT);
    if enabled {
        p.arrow(
            pos2(r.right() - 33., y + 29.),
            vec2(16., 0.),
            Stroke::new(2_f32, color),
        );
    }
    enabled && res.clicked()
}

pub(super) fn gain(ui: &mut Ui, t: &mut Tuning, actual: Option<Tuning>) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.;
        ui.spacing_mut().slider_width = 85.;
        let previous = t.mode;
        ui.selectable_value(&mut t.mode, GainMode::Manual, "Manual")
            .on_hover_text("Hold a fixed tuner gain.");
        ui.selectable_value(&mut t.mode, GainMode::Adaptive, "Airscribe AGC")
            .on_hover_text(
                "Adjust tuner gain one step at a time using input level and repeated clipping.",
            );
        ui.selectable_value(&mut t.mode, GainMode::Tuner, "RTL AGC")
            .on_hover_text(
                "Let the tuner choose its own gain. Watch for clipping with an amplified antenna.",
            );
        if previous == GainMode::Adaptive
            && t.mode == GainMode::Manual
            && let Some(current) = actual.filter(|a| a.mode == GainMode::Adaptive)
        {
            t.gain = current.gain;
        }
        ui.separator();
        match t.mode {
            GainMode::Manual => {
                let mut index = GAINS.binary_search(&t.gain).unwrap();
                ui.add(Slider::new(&mut index, 0..=GAINS.len() - 1).show_value(false));
                t.gain = GAINS[index];
                ui.monospace(format!("{:.1} dB", t.gain as f32 / 10.));
            }
            GainMode::Adaptive => {
                if let Some(current) = actual.filter(|a| a.mode == GainMode::Adaptive) {
                    ui.monospace(format!("{:.1} dB", current.gain as f32 / 10.));
                } else {
                    ui.monospace(format!("Start {:.1} dB", t.gain as f32 / 10.));
                }
            }
            GainMode::Tuner => {
                ui.colored_label(CAUTION, "Watch clipping");
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add(DragValue::new(&mut t.ppm).range(-50..=50).suffix(" ppm"))
                .on_hover_text("Frequency correction. Drag or click to enter a value.");
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usb_watch_repeats_rescans_and_exits_on_close() {
        let timeout = Duration::from_secs(2);
        let mut counts = [0, 1, 2, 1, 0].into_iter();
        let watch = UsbWatch::start(Duration::from_millis(5), move || {
            Ok(counts.next().unwrap_or(0))
        });
        for expected in [0, 1, 2, 1, 0] {
            assert_eq!(watch.updates.recv_timeout(timeout).unwrap(), Ok(expected));
        }
        drop(watch);

        // Use a long interval so only the button can trigger the second count.
        let (alive, closed) = mpsc::channel::<()>();
        let watch = UsbWatch::start(Duration::from_secs(60), move || {
            let _keep_alive = &alive;
            Ok(1)
        });
        assert_eq!(watch.updates.recv_timeout(timeout).unwrap(), Ok(1));
        watch.refresh.try_send(()).unwrap();
        assert_eq!(watch.updates.recv_timeout(timeout).unwrap(), Ok(1));
        drop(watch);
        assert_eq!(
            closed.recv_timeout(timeout),
            Err(mpsc::RecvTimeoutError::Disconnected)
        );
    }

    #[test]
    fn hotplug_keeps_the_draft_and_recovers_missing_manual_inputs() {
        let mut chooser = Chooser::new(Settings::default());
        let (tx, updates) = mpsc::sync_channel(1);
        let (refresh, _requests) = mpsc::sync_channel(1);
        chooser.watch = Some(UsbWatch { refresh, updates });
        let update = |chooser: &mut Chooser, count| {
            tx.try_send(count).unwrap();
            chooser.poll_usb();
            chooser.assignment()
        };
        assert_eq!(update(&mut chooser, Ok(0)), None);
        assert_eq!(
            update(&mut chooser, Ok(1)),
            Some(Assignment::Single(Band::Es, 0))
        );
        assert!(!chooser.usb_changed);
        assert_eq!(update(&mut chooser, Ok(2)), Some(Assignment::Auto));
        assert!(chooser.usb_changed);
        chooser.assign(0, Some(1));
        chooser.assign(1, Some(0));
        chooser.draft.tuning[0].bias = false;
        chooser.draft.tuning[1].ppm = 12;
        chooser.draft.simulation = Links::Only(Band::Uat);
        chooser.poll_usb();
        assert_eq!(chooser.assignment(), Some(Assignment::Pair([1, 0])));
        assert_eq!(update(&mut chooser, Ok(1)), None);
        assert_eq!(update(&mut chooser, Ok(0)), None);
        assert_eq!(
            update(&mut chooser, Err("temporarily unavailable".into())),
            None
        );
        assert_eq!(update(&mut chooser, Ok(2)), Some(Assignment::Pair([1, 0])));
        assert!(!chooser.draft.tuning[0].bias);
        assert_eq!(chooser.draft.tuning[1].ppm, 12);
        assert_eq!(chooser.draft.simulation, Links::Only(Band::Uat));
    }

    #[test]
    fn discovery_defaults_do_not_change_simulation() {
        let mut chooser = Chooser::new(Settings::default());
        assert_eq!(chooser.assignment(), None);
        for (count, expected) in [
            (0, None),
            (1, Some(Assignment::Single(Band::Es, 0))),
            (2, Some(Assignment::Auto)),
            (3, None),
        ] {
            chooser.scan = Scan::Found(count);
            assert_eq!(chooser.assignment(), expected);
            assert_eq!(chooser.draft.links(Mode::Demo), Links::Both);
        }
        chooser.scan = Scan::Failed("no library".into());
        assert_eq!(chooser.assignment(), None);
    }

    #[test]
    fn manual_choices_swap_move_disable_and_require_detected_devices() {
        let mut chooser = Chooser::new(Settings::default());
        chooser.scan = Scan::Found(4);
        chooser.assign(0, Some(3));
        chooser.assign(1, Some(1));
        chooser.draft.tuning[0].bias = false;
        chooser.assign(0, Some(1));
        assert_eq!(chooser.assignment(), Some(Assignment::Pair([1, 3])));
        assert!(!chooser.draft.tuning[1].bias);
        chooser.scan = Scan::Found(2);
        assert_eq!(chooser.assignment(), None);
        chooser.assign(1, None);
        assert_eq!(chooser.assignment(), Some(Assignment::Single(Band::Es, 1)));
        chooser.assign(1, Some(1));
        assert_eq!(chooser.assignment(), Some(Assignment::Single(Band::Uat, 1)));
        chooser.assign(1, None);
        assert_eq!(chooser.assignment(), None);
    }

    #[test]
    fn chooser_gates_live_and_keeps_simulation_available() {
        let ctx = Context::default();
        theme::apply(&ctx);
        let mut app = App::new(Mode::Off, Settings::default(), None);
        let mut chooser = app.receiver_draft.take().unwrap();
        for (initial, on_release, pos, expected) in [
            (0, 0, pos2(150., 110.), None),
            (0, 0, pos2(460., 110.), Some(Mode::Demo)),
            // Don't start a different setup if a radio disappears mid-click.
            (2, 1, pos2(150., 110.), None),
            (1, 1, pos2(188., 244.), None),
            (1, 1, pos2(150., 110.), Some(Mode::Live)),
        ] {
            chooser.scan = Scan::Found(initial);
            let mut action = None;
            for pressed in [None, Some(true), Some(false)] {
                if pressed == Some(false) {
                    chooser.scan = Scan::Found(on_release);
                }
                let mut events = vec![Event::PointerMoved(pos)];
                if let Some(pressed) = pressed {
                    events.push(Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    });
                }
                let _ = ctx.run(
                    RawInput {
                        screen_rect: Some(rect(0., 0., 642., 600.)),
                        events,
                        ..Default::default()
                    },
                    |ctx| {
                        CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                            action = chooser.controls(ui, &mut app).0;
                        });
                    },
                );
            }
            assert_eq!(action, expected);
            assert_eq!(app.engine.mode, Mode::Off);
        }
        assert_eq!(chooser.assignment(), Some(Assignment::Single(Band::Uat, 0)));
    }

    #[test]
    fn manual_dropdowns_inside_modal_change_only_the_pending_assignment() {
        let ctx = Context::default();
        theme::apply(&ctx);
        let mut app = App::new(Mode::Off, Settings::default(), None);
        app.receiver_draft.as_mut().unwrap().scan = Scan::Found(2);
        let frame = |app: &mut App, events| {
            ctx.run(
                RawInput {
                    screen_rect: Some(rect(0., 0., 1080., 720.)),
                    events,
                    ..Default::default()
                },
                |ctx| app.receiver(ctx),
            )
        };
        let click = |app: &mut App, caption: &str| {
            // Allow the modal and any newly opened popup to measure their contents.
            frame(app, vec![]);
            let output = frame(app, vec![]);
            let pos = output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    Shape::Text(t) if t.galley.text() == caption => {
                        Some(t.visual_bounding_rect().center())
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("Missing {caption}"));
            for pressed in [true, false] {
                frame(
                    app,
                    vec![
                        Event::PointerMoved(pos),
                        Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::NONE,
                        },
                    ],
                );
            }
        };
        click(&mut app, "Manual");
        click(&mut app, "RTL #0");
        click(&mut app, "RTL #1  ·  swap");
        assert_eq!(
            app.receiver_draft.as_ref().unwrap().assignment(),
            Some(Assignment::Pair([1, 0]))
        );
        click(&mut app, "RTL #0");
        click(&mut app, "Disabled");
        assert_eq!(
            app.receiver_draft.as_ref().unwrap().assignment(),
            Some(Assignment::Single(Band::Es, 1))
        );
        click(&mut app, "Both links");
        click(&mut app, "UAT only");
        assert_eq!(
            app.receiver_draft.as_ref().unwrap().draft.simulation,
            Links::Only(Band::Uat)
        );
        assert_eq!(app.config.assignment, Assignment::Auto);
    }

    #[test]
    fn switching_links_clears_a_previous_filter_and_held_frame() {
        let mut app = App::new(Mode::Off, Settings::default(), None);
        let mut samples = vec![rustfft::num_complex::Complex32::default(); 16384];
        crate::sim::Sim::new().fill(Band::Es, 0., &mut samples);
        crate::dsp::Demod::new(Band::Es).push(&samples, |p| app.traffic.push(p));
        app.filter = 1;
        app.hold();
        assert!(app.traffic.held.is_some());
        app.config.simulation = Links::Only(Band::Uat);
        app.restart(Mode::Demo);
        assert_eq!(app.filter, 0);
        assert!(app.traffic.current().is_none());
        assert!(app.traffic.held.is_none());
    }
}
