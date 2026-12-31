use super::*;
use crate::{
    engine::Order,
    gain::{GAINS, GainMode},
    rtl::Tuning,
};

impl App {
    pub(super) fn receiver(&mut self, ctx: &Context) {
        let mut draft = self.receiver_draft.take().unwrap();
        let mut action = None;
        let mut close = false;
        // Keep the launch buttons stationary when changing the number of radios.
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
            .show(ctx, |ui| {
                self.receiver_controls(ui, &mut draft, &mut action, &mut close);
            });
        if let Some(mode) = action {
            if mode != Mode::Off {
                self.config = draft;
            }
            self.restart(mode);
        } else if close || modal.should_close() {
            if self.engine.mode == Mode::Off {
                self.config = draft;
            }
        } else {
            self.receiver_draft = Some(draft);
        }
    }

    fn receiver_controls(
        &mut self,
        ui: &mut Ui,
        draft: &mut Settings,
        action: &mut Option<Mode>,
        close: &mut bool,
    ) {
        let active = self.engine.mode;
        let was_current = same_inputs(&self.config, draft);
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
                if ui.button("Close").clicked() {
                    *close = true;
                }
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
        ui.horizontal(|ui| {
            ui.label("Data links");
            for (links, title, accent) in [
                (Links::Both, "Both", None),
                (Links::Only(Band::Es), "1090ES only", Some(ES)),
                (Links::Only(Band::Uat), "UAT only", Some(UAT)),
            ] {
                let r = ui
                    .allocate_space(vec2(if links == Links::Both { 60. } else { 98. }, 27.))
                    .1;
                if accented_button(ui, r, title, draft.links == links, accent) {
                    draft.links = links;
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let hint = if active != Mode::Off && self.config.links != draft.links {
                    "Changes on start or restart"
                } else if draft.links == Links::Both {
                    "Live requires two RTL-SDRs"
                } else {
                    "Live requires one RTL-SDR"
                };
                ui.colored_label(SOFT, hint);
            });
        });
        ui.horizontal(|ui| {
            if source(ui, Mode::Live, active, draft.links) {
                *action = Some(Mode::Live);
            }
            if source(ui, Mode::Demo, active, draft.links) {
                *action = Some(Mode::Demo);
            }
        });
        ui.add_space(3.);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("LIVE SETTINGS")
                    .monospace()
                    .size(13.)
                    .color(SOFT),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let hint = if active == Mode::Live && same_inputs(&self.config, draft) {
                    "Gain, correction and bias apply immediately"
                } else {
                    "Applied only when live reception starts"
                };
                ui.label(RichText::new(hint).size(14.).color(SOFT));
            });
        });
        ui.separator();
        if draft.links == Links::Both {
            ui.horizontal(|ui| {
                ui.label("Device order");
                ui.selectable_value(&mut draft.order, Order::Auto, "Auto");
                ui.selectable_value(&mut draft.order, Order::Normal, "#0 on 1090 MHz");
                ui.selectable_value(&mut draft.order, Order::Swap, "#1 on 1090 MHz");
            });
            let hint = if draft.tuning.iter().all(|t| t.bias) {
                "Order applies at start. Auto probes both SAWbird paths at equal gain."
            } else {
                "Order applies at start. With either bias tee off, Auto uses #0 on 1090 MHz."
            };
            ui.colored_label(SOFT, hint);
        } else {
            ui.horizontal(|ui| {
                ui.label("RTL-SDR index");
                ui.add(DragValue::new(&mut draft.device).prefix("#").speed(0.1))
                    .on_hover_text("Drag or click to enter the USB device index.");
                ui.colored_label(SOFT, "Use #0 when only one radio is connected.");
            });
        }
        let current = same_inputs(&self.config, draft);
        if active == Mode::Live && current && !was_current {
            // Returning to the running radios must not apply edits for another device.
            draft.tuning = self.config.tuning;
        }
        for &i in draft.links.indices() {
            self.radio_controls(ui, i, &mut draft.tuning[i], current);
        }
        if active == Mode::Live && current {
            self.config.tuning = draft.tuning;
        }
        if active != Mode::Off {
            ui.separator();
            if ui.button("Stop & power down").clicked() {
                *action = Some(Mode::Off);
            }
        }
    }
    fn radio_controls(&self, ui: &mut Ui, i: usize, t: &mut Tuning, current: bool) {
        let band = BANDS[i];
        ui.separator();
        let (device, actual, clip, error) = if current {
            let f = self.engine.feeds[i].lock().unwrap();
            let s = &f.stats;
            (s.device, s.actual, s.clip, s.error.clone())
        } else {
            (None, None, 0., None)
        };
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("{}   /   {} MHz", band.link(), band.mhz()))
                    .color(INK)
                    .size(18.),
            );
            if let Some(id) = device {
                ui.monospace(format!("RTL #{id}"));
            }
            if actual.is_some() {
                ui.colored_label(
                    if clip >= 0.05 { CAUTION } else { SOFT },
                    format!("{clip:.3}% clip"),
                );
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let visuals = &mut ui.visuals_mut().widgets;
                for style in [
                    &mut visuals.inactive,
                    &mut visuals.hovered,
                    &mut visuals.active,
                ] {
                    style.corner_radius = CornerRadius::same(4);
                    style.bg_stroke = Stroke::new(1_f32, SOFT);
                }
                ui.checkbox(&mut t.bias, "Bias tee · DC on coax")
                    .on_hover_text(
                        "Enable only for a compatible, unpowered load. Disable for a passive antenna or external power.",
                    );
            });
        });
        ui.push_id(i, |ui| gain(ui, t, actual));
        if let Some(e) = error {
            ui.colored_label(FAULT, e);
        }
    }
}

fn same_inputs(a: &Settings, b: &Settings) -> bool {
    a.links == b.links
        && match a.links {
            Links::Both => a.order == b.order,
            Links::Only(_) => a.device == b.device,
        }
}

fn source(ui: &mut Ui, mode: Mode, active: Mode, links: Links) -> bool {
    let color = source_color(mode);
    let (caption, description) = if mode == Mode::Live {
        (
            "Live",
            match links {
                Links::Both => "Dual RTL-SDR   /   1090 + 978 MHz",
                Links::Only(Band::Es) => "RTL-SDR   /   1090 MHz",
                Links::Only(Band::Uat) => "RTL-SDR   /   978 MHz",
            },
        )
    } else {
        ("Simulation", "Generated I/Q   /   No USB required")
    };
    let (r, res) = ui.allocate_exact_size(vec2(316., 88.), Sense::click());
    let res = res.on_hover_cursor(CursorIcon::PointingHand);
    let p = ui.painter();
    let hot = res.hovered() || res.has_focus();
    p.rect_filled(r, 12., if hot { HOVER } else { CONTROL });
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
    let a = pos2(r.right() - 33., y + 29.);
    p.arrow(a, vec2(16., 0.), Stroke::new(2_f32, color));
    res.clicked()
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
    fn startup_choices_are_distinct_and_leave_usb_idle_until_launch() {
        let ctx = Context::default();
        theme::apply(&ctx);
        let mut app = App::new(Mode::Off, Settings::default(), None);
        let mut draft = app.receiver_draft.unwrap();
        let es = Links::Only(Band::Es);
        let uat = Links::Only(Band::Uat);
        for (pos, links, expected) in [
            (pos2(185., 92.), es, None),
            (pos2(150., 155.), es, Some(Mode::Live)),
            (pos2(290., 92.), uat, None),
            (pos2(460., 155.), uat, Some(Mode::Demo)),
            (pos2(92., 92.), Links::Both, None),
        ] {
            let mut action = None;
            for pressed in [None, Some(true), Some(false)] {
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
                            app.receiver_controls(ui, &mut draft, &mut action, &mut false);
                        });
                    },
                );
            }
            assert_eq!(action, expected);
            assert_eq!(draft.links, links);
            assert_eq!(app.config.links, Links::Both);
            assert_eq!(app.engine.mode, Mode::Off);
        }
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
        app.config.links = Links::Only(Band::Uat);
        app.restart(Mode::Demo);
        assert_eq!(app.filter, 0);
        assert!(app.traffic.current().is_none());
        assert!(app.traffic.held.is_none());
    }
}
