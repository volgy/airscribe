use super::*;
use crate::{
    engine::Order,
    gain::{GAINS, GainMode},
    rtl::Tuning,
};

impl App {
    pub(super) fn receiver(&mut self, ctx: &Context) {
        let mut action = None;
        let mut close = false;
        let modal = Modal::new(Id::new("receivers"))
            .backdrop_color(Color32::from_black_alpha(184))
            .frame(
                Frame::NONE
                    .fill(PANEL)
                    .stroke((1., EDGE))
                    .corner_radius(10.)
                    .inner_margin(24),
            )
            .show(ctx, |ui| {
                self.receiver_controls(ui, &mut action, &mut close);
            });
        if let Some(mode) = action {
            self.restart(mode);
        } else if close || modal.should_close() {
            self.receiver_open = false;
        }
    }

    fn receiver_controls(&mut self, ui: &mut Ui, action: &mut Option<Mode>, close: &mut bool) {
        let active = self.engine.mode;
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
            if source(ui, Mode::Live, active) {
                *action = Some(Mode::Live);
            }
            if source(ui, Mode::Demo, active) {
                *action = Some(Mode::Demo);
            }
        });
        ui.add_space(3.);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("LIVE SETTINGS")
                    .monospace()
                    .size(13.)
                    .color(source_color(Mode::Live)),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let hint = if active == Mode::Live {
                    "Gain, correction and bias apply immediately"
                } else {
                    "Applied only when live reception starts"
                };
                ui.label(RichText::new(hint).size(14.).color(SOFT));
            });
        });
        ui.separator();
        ui.horizontal(|ui| {
            ui.label("Device order");
            ui.selectable_value(&mut self.config.order, Order::Auto, "Auto");
            ui.selectable_value(&mut self.config.order, Order::Normal, "#0 on 1090 MHz");
            ui.selectable_value(&mut self.config.order, Order::Swap, "#1 on 1090 MHz");
        });
        let dual = self.config.tuning.iter().all(|t| t.bias);
        let order_hint = if dual {
            "Order applies at start. Auto probes both SAWbird paths at equal gain."
        } else {
            "Order applies at start. With either bias tee off, Auto uses #0 on 1090 MHz."
        };
        ui.colored_label(SOFT, order_hint);
        for i in 0..BANDS.len() {
            self.radio_controls(ui, i);
        }
        ui.separator();
        let power = match self.config.tuning.map(|t| t.bias) {
            [true, true] => "BOTH ON",
            [false, false] => "BOTH OFF",
            [true, false] => "1090 ONLY",
            [false, true] => "978 ONLY",
        };
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("BIAS   /   {power}"))
                    .monospace()
                    .size(14.)
                    .color(if self.config.tuning.iter().any(|t| t.bias) {
                        CAUTION
                    } else {
                        SOFT
                    }),
            );
            ui.label("DC on coax. Use only with compatible, unpowered loads.");
        });
        if active != Mode::Off && ui.button("Stop & power down").clicked() {
            *action = Some(Mode::Off);
        }
    }
    fn radio_controls(&mut self, ui: &mut Ui, i: usize) {
        let band = BANDS[i];
        ui.separator();
        let (device, actual, clip, error) = {
            let f = self.engine.feeds[i].lock().unwrap();
            let s = &f.stats;
            (s.device, s.actual, s.clip, s.error.clone())
        };
        let t = &mut self.config.tuning[i];
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("{}   /   {} MHz", band.link(), band.mhz()))
                    .color(LINKS[i])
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
                ui.checkbox(&mut t.bias, "Bias tee");
            });
        });
        ui.push_id(i, |ui| gain(ui, t, actual));
        if let Some(e) = error {
            ui.colored_label(FAULT, e);
        }
    }
}

fn source(ui: &mut Ui, mode: Mode, active: Mode) -> bool {
    let color = source_color(mode);
    let (caption, description) = if mode == Mode::Live {
        ("Live", "Dual RTL-SDR   /   1090 + 978 MHz")
    } else {
        ("Simulation", "Generated I/Q   /   No USB required")
    };
    let (r, res) = ui.allocate_exact_size(vec2(316., 88.), Sense::click());
    let res = res.on_hover_cursor(CursorIcon::PointingHand);
    let p = ui.painter();
    let hot = res.hovered() || res.has_focus();
    p.rect_filled(r, 12., color.gamma_multiply(if hot { 0.22 } else { 0.10 }));
    p.rect_stroke(
        r,
        12.,
        (
            1.,
            if hot {
                color
            } else {
                color.gamma_multiply(0.5)
            },
        ),
        StrokeKind::Inside,
    );
    let x = r.left() + 18.;
    let y = r.top();
    let verb = if mode == active { "Restart" } else { "Start" };
    label(p, x, y + 29., format!("{verb} {caption}"), 24., color);
    label(p, x, y + 61., description, 16., INK);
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
        assert!(app.receiver_open);
        for (x, expected) in [(150., Mode::Live), (460., Mode::Demo)] {
            let pos = pos2(x, 110.);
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
                            app.receiver_controls(ui, &mut action, &mut false);
                        });
                    },
                );
            }
            assert_eq!(action, Some(expected));
            assert_eq!(app.engine.mode, Mode::Off);
        }
    }
}
