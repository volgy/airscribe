use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Center {
    Auto,
    Coordinates,
    Address,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Layers {
    pub borders: bool,
    pub counties: bool,
    pub cities: bool,
    pub roads: bool,
    pub water: bool,
    pub airports: bool,
    pub runways: bool,
    pub grid: bool,
    pub rings: bool,
}
impl Default for Layers {
    fn default() -> Self {
        Self {
            borders: true,
            counties: false,
            cities: true,
            roads: true,
            water: true,
            airports: true,
            runways: true,
            grid: true,
            rings: true,
        }
    }
}

pub(super) struct SettingsDialog {
    choice: Center,
    lat: String,
    lon: String,
    query: String,
    selected: Option<Hit>,
    range: f32,
    layers: Layers,
}

fn coordinates(lat: &str, lon: &str) -> Option<Point> {
    let lat = lat.trim().parse::<f64>().ok()?;
    let lon = lon.trim().parse::<f64>().ok()?;
    (lat.abs() <= 90. && lon.abs() <= 180.).then_some([lat, lon])
}

impl SettingsDialog {
    pub fn new(map: &Map) -> Self {
        Self {
            choice: map.choice,
            lat: map.center[0].to_string(),
            lon: map.center[1].to_string(),
            query: map
                .location
                .as_ref()
                .map_or_else(String::new, |(q, _)| q.clone()),
            selected: map.location.as_ref().map(|(_, hit)| hit.clone()),
            range: map.range,
            layers: map.layers,
        }
    }

    fn target(&self, map: &Map) -> Option<Point> {
        match self.choice {
            Center::Auto => Some(map.anchor.unwrap_or(HOME)),
            Center::Coordinates => coordinates(&self.lat, &self.lon),
            Center::Address => self.selected.as_ref().map(|h| h.point),
        }
    }
    fn apply(self, map: &mut Map) {
        if let Some(point) = self.target(map) {
            map.center = point;
            map.choice = self.choice;
            map.layers = self.layers;
            map.range = self.range;
            if let Some(hit) = self.selected {
                map.location = Some((self.query, hit));
            }
        }
    }

    fn controls(&mut self, ui: &mut Ui, map: &mut Map) -> Option<bool> {
        let mut action = None;
        ui.set_width(590.);
        ui.spacing_mut().item_spacing = vec2(10., 9.);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Map settings").size(27.));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("{:.5}°   {:.5}°", map.center[0], map.center[1]))
                        .monospace()
                        .color(SOFT),
                );
            });
        });
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(RichText::new("Center").size(17.));
            for (mode, name) in [
                (Center::Auto, "Auto"),
                (Center::Coordinates, "Lat / lon"),
                (Center::Address, "Place or address"),
            ] {
                if ui.selectable_value(&mut self.choice, mode, name).changed()
                    && mode == Center::Auto
                {
                    self.range = if map.source == Mode::Live { 85. } else { 45. };
                }
            }
        });
        match self.choice {
            Center::Auto => {
                ui.label("Live centers once on the first aircraft position of the session. Simulation centers on Nashville International (KBNA).");
            }
            Center::Coordinates => {
                ui.horizontal(|ui| {
                    ui.label("Latitude");
                    ui.add(TextEdit::singleline(&mut self.lat).desired_width(168.));
                    ui.label("Longitude");
                    ui.add(TextEdit::singleline(&mut self.lon).desired_width(168.));
                });
                let valid = self.target(map).is_some();
                ui.colored_label(
                    if valid { SOFT } else { CAUTION },
                    "Decimal degrees. Latitude −90 to 90, longitude −180 to 180. South and west are negative.",
                );
            }
            Center::Address => {
                if map.search.show(ui, &mut self.query, &mut self.selected)
                    && self.selected.as_ref().is_some_and(|h| h.airport)
                {
                    self.range = 3.;
                }
                if let Some(hit) = &self.selected {
                    ui.add(
                        Label::new(
                            RichText::new(format!(
                                "{:.5}°, {:.5}°    {}",
                                hit.point[0], hit.point[1], hit.name
                            ))
                            .color(SOFT),
                        )
                        .truncate(),
                    );
                } else {
                    ui.colored_label(SOFT, "Choose a result to center the map.");
                }
            }
        }
        ui.horizontal(|ui| {
            ui.label("Radius");
            ui.spacing_mut().slider_width = 248.;
            ui.add(
                Slider::new(&mut self.range, 1.0..=350.)
                    .logarithmic(true)
                    .suffix(" NM")
                    .max_decimals(1),
            );
            for (r, title) in [(3., "Airport"), (45., "Local"), (150., "Region")] {
                if ui.button(title).clicked() {
                    self.range = r;
                }
            }
        });
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(RichText::new("Layers").size(17.));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Reset layers").clicked() {
                    self.layers = Layers::default();
                }
            });
        });
        let l = &mut self.layers;
        ui.columns(3, |c| {
            c[0].checkbox(&mut l.borders, "Countries & states")
                .on_hover_text("Country borders and state or province lines");
            c[0].checkbox(&mut l.counties, "US counties")
                .on_hover_text("Visible within 110 NM");
            c[0].checkbox(&mut l.cities, "Cities");
            c[1].checkbox(&mut l.airports, "Airports");
            c[1].checkbox(&mut l.runways, "Runways")
                .on_hover_text("Zoom in to see runway numbers. Hover over a runway for details.");
            c[1].checkbox(&mut l.water, "Rivers & lakes");
            c[2].checkbox(&mut l.roads, "Roads")
                .on_hover_text("North America, within 170 NM");
            c[2].checkbox(&mut l.rings, "Range rings");
            c[2].checkbox(&mut l.grid, "Grid");
        });
        ui.colored_label(
            SOFT,
            "Zoom in for smaller airports and runway numbers. For visualization only.",
        );
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!(
                    "Airport data   /   {}",
                    include_str!("../../../assets/map-date.txt").trim()
                ))
                .color(SOFT),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add_enabled(
                        self.target(map).is_some(),
                        Button::new("Apply").fill(SELECTED).min_size(vec2(88., 30.)),
                    )
                    .clicked()
                {
                    action = Some(true);
                }
                if ui.button("Cancel").clicked() {
                    action = Some(false);
                }
            });
        });
        action
    }
}

impl Map {
    pub fn settings(&mut self, ctx: &Context) {
        let Some(mut dialog) = self.dialog.take() else {
            return;
        };
        let id = Id::new("map-settings");
        let top = (ctx.screen_rect().height() * 0.5 - 302.).max(8.);
        let modal = Modal::new(id)
            .area(Modal::default_area(id).anchor(Align2::CENTER_TOP, vec2(0., top)))
            .backdrop_color(Color32::from_black_alpha(172))
            .frame(
                Frame::NONE
                    .fill(PANEL)
                    .stroke((1., EDGE))
                    .corner_radius(10.)
                    .inner_margin(22),
            )
            .show(ctx, |ui| dialog.controls(ui, self));
        match modal.inner {
            Some(true) => dialog.apply(self),
            Some(false) => {}
            None if !modal.should_close() => self.dialog = Some(dialog),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coordinate_limits_and_session_center() {
        assert_eq!(coordinates("-90", " 180 "), Some([-90., 180.]));
        for (lat, lon) in [
            ("91", "2"),
            ("0", "-181"),
            ("NaN", "1"),
            ("", "0"),
            ("1", "inf"),
        ] {
            assert!(coordinates(lat, lon).is_none());
        }
        let mut map = Map::new(Mode::Demo);
        let mut draft = SettingsDialog::new(&map);
        draft.choice = Center::Coordinates;
        draft.lat = "35".into();
        draft.lon = "-86".into();
        draft.layers.counties = true;
        draft.apply(&mut map);
        map.reset(Mode::Live);
        assert_eq!(map.center, [35., -86.]);
        assert!(map.layers.counties);
        map.anchor = Some([40., -75.]);
        let mut draft = SettingsDialog::new(&map);
        draft.choice = Center::Auto;
        draft.apply(&mut map);
        assert_eq!(map.center, [40., -75.]);
        map.reset(Mode::Demo);
        assert_eq!(map.center, HOME);
    }

    #[test]
    fn map_dialog_search_select_and_cancel_at_minimum_width() {
        let ctx = Context::default();
        theme::apply(&ctx);
        let mut map = Map::new(Mode::Off);
        let mut traffic = Traffic::default();
        let frame = |map: &mut Map, traffic: &mut Traffic, events| {
            ctx.run(
                RawInput {
                    screen_rect: Some(rect(0., 0., 1080., 720.)),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default().show(ctx, |ui| {
                        map.draw(ui, rect(14., 73., 589., 395.), traffic, 0, Links::Both)
                    });
                    map.settings(ctx);
                },
            )
        };
        let mut click = |map: &mut Map, caption: &str| {
            frame(map, &mut traffic, vec![]);
            let output = frame(map, &mut traffic, vec![]);
            let pos = output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    Shape::Text(t) if t.galley.text().starts_with(caption) => {
                        Some(t.visual_bounding_rect().center())
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("Missing {caption}"));
            assert!(pos.y < 720.);
            for pressed in [true, false] {
                frame(
                    map,
                    &mut traffic,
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
        click(&mut map, "Map…");
        click(&mut map, "Place or address");
        map.dialog.as_mut().unwrap().query = "kbna".into();
        click(&mut map, "KBNA  ·");
        click(&mut map, "US counties");
        click(&mut map, "Apply");
        assert!(!map.dialog_open());
        assert_eq!(map.center, HOME);
        assert_eq!(map.range, 3.);
        assert!(map.layers.counties);
        click(&mut map, "Map…");
        click(&mut map, "Auto");
        click(&mut map, "Cancel");
        assert_eq!(map.range, 3.);
        assert!(map.choice == Center::Address);
    }
}
