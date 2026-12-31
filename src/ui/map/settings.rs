use super::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Center {
    Auto,
    Coordinates,
    Address,
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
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

#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum SavedCenter {
    #[default]
    Auto,
    Coordinates(Point),
    Place(Hit),
}

#[derive(Serialize, Deserialize)]
pub(in crate::ui) struct MapPreferences {
    #[serde(default)]
    center: SavedCenter,
    radius_nm: f32,
    #[serde(default)]
    layers: Layers,
}

fn valid_point([lat, lon]: Point) -> bool {
    lat.abs() <= 90. && lon.abs() <= 180.
}

impl MapPreferences {
    pub fn valid(&self) -> bool {
        (1.0..=350.).contains(&self.radius_nm)
            && match &self.center {
                SavedCenter::Auto => true,
                SavedCenter::Coordinates(point) => valid_point(*point),
                SavedCenter::Place(hit) => valid_point(hit.point) && !hit.name.trim().is_empty(),
            }
    }
}

pub(super) struct SettingsDialog {
    choice: Center,
    lat: CoordinateField,
    lon: CoordinateField,
    query: String,
    selected: Option<Hit>,
    focus_search: bool,
    previous: Option<Hit>,
    range: f32,
    layers: Layers,
    preview: Option<Background>,
}

// Keep full precision for the map even when the field displays rounded degrees.
struct CoordinateField {
    text: String,
    value: Option<f64>,
}

impl CoordinateField {
    fn new(degrees: f64) -> Self {
        let mut field = Self {
            text: String::new(),
            value: Some(degrees),
        };
        field.format();
        field
    }

    fn parse(&mut self, limit: f64) {
        self.value = self
            .text
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|v| v.abs() <= limit);
    }

    fn format(&mut self) {
        if let Some(value) = self.value {
            self.text = format!("{value:.5}");
            if self.text == "-0.00000" {
                self.text.remove(0);
            }
        }
    }
}

impl SettingsDialog {
    pub fn new(map: &Map) -> Self {
        Self {
            choice: map.choice,
            lat: CoordinateField::new(map.center[0]),
            lon: CoordinateField::new(map.center[1]),
            query: String::new(),
            selected: map.location.clone(),
            focus_search: false,
            previous: None,
            range: map.range,
            layers: map.layers,
            preview: None,
        }
    }

    fn target(&self, map: &Map) -> Option<Point> {
        match self.choice {
            Center::Auto => Some(map.anchor.unwrap_or(HOME)),
            Center::Coordinates => Some([self.lat.value?, self.lon.value?]),
            Center::Address => self.selected.as_ref().map(|h| h.point),
        }
    }

    fn apply(self, map: &mut Map) -> Option<MapPreferences> {
        let center = match self.choice {
            Center::Auto => SavedCenter::Auto,
            Center::Coordinates => SavedCenter::Coordinates(self.target(map)?),
            Center::Address => SavedCenter::Place(self.selected?),
        };
        let preferences = MapPreferences {
            center,
            radius_nm: self.range,
            layers: self.layers,
        };
        map.restore(&preferences);
        Some(preferences)
    }

    fn controls(&mut self, ui: &mut Ui, map: &mut Map) -> Option<bool> {
        ui.set_min_size(vec2(864., 598.));
        ui.set_max_size(vec2(864., 598.));
        let start = ui.min_rect().min;
        let (x, y) = (start.x, start.y);
        let p = ui.painter().clone();
        let end = x + 864.;
        let left = rect(x, y + 62., 504., 470.);
        let right_panel = rect(x + 550., y + 62., 314., 470.);

        crosshair(&p, pos2(x + 15., y + 16.), 14.);
        label(&p, x + 42., y + 15., "Map settings", 30., INK);
        right(
            &p,
            end,
            y + 16.,
            format!(
                "AIRPORT DATA   {}",
                include_str!("../../../assets/map-date.txt").trim()
            ),
            13.,
            SOFT,
        );
        for dy in [47., 542.] {
            line(&p, pos2(x, y + dy), pos2(end, y + dy), EDGE);
        }
        line(
            &p,
            pos2(x + 527., left.top()),
            pos2(x + 527., left.bottom()),
            EDGE,
        );

        self.layers.show(ui, right_panel, self.range);
        self.center_controls(ui, left, map);
        self.radius(ui, rect(x, y + 448., 504., 80.));

        let valid = self.target(map).is_some();
        let note = match (self.choice, valid) {
            (Center::Address, false) => "Choose a search result to enable Apply.",
            (Center::Coordinates, false) => "Enter a valid latitude and longitude.",
            (Center::Address, true) => "Apply saves this place and its coordinates on this device.",
            _ => "Apply saves the center, radius and layers on this device.",
        };
        label(
            &p,
            x,
            y + 577.,
            note,
            16.,
            if valid { SOFT } else { MAP_ACCENT },
        );
        if ui
            .put(rect(end - 226., y + 556., 100., 42.), Button::new("Cancel"))
            .clicked()
        {
            return Some(false);
        }
        let mut actions = ui.new_child(
            UiBuilder::new()
                .max_rect(rect(end - 114., y + 556., 114., 42.))
                .layout(Layout::centered_and_justified(Direction::TopDown)),
        );
        let apply = Button::new(RichText::new("Apply").size(19.).color(BG))
            .fill(MAP_ACCENT)
            .min_size(actions.available_size());
        actions.add_enabled(valid, apply).clicked().then_some(true)
    }

    fn center_controls(&mut self, ui: &mut Ui, area: Rect, map: &mut Map) {
        let (x, y) = (area.left(), area.top());
        let p = ui.painter().clone();
        label(&p, x, y + 15., "Map center", 23., INK);
        for (choice, name, dx, width) in [
            (Center::Auto, "Auto", 0., 106.),
            (Center::Coordinates, "Lat / lon", 114., 144.),
            (Center::Address, "Place or address", 266., 238.),
        ] {
            if option(
                ui,
                rect(x + dx, y + 39., width, 40.),
                name,
                self.choice == choice,
            ) && self.choice != choice
            {
                if choice == Center::Coordinates
                    && let Some(point) = self.target(map)
                {
                    self.lat = CoordinateField::new(point[0]);
                    self.lon = CoordinateField::new(point[1]);
                }
                if choice == Center::Auto {
                    self.range = map.auto_range.unwrap_or_else(|| default_range(map.source));
                }
                self.choice = choice;
                self.focus_search = choice == Center::Address && self.selected.is_none();
            }
        }
        let body = rect(x, y + 93., area.width(), 280.);
        let top = body.top();
        let waiting =
            self.choice == Center::Auto && map.source == Mode::Live && map.anchor.is_none();
        match self.choice {
            Center::Auto => {
                for (i, (mode, title, text)) in [
                    (
                        Mode::Live,
                        "Live",
                        "Center on the first aircraft position of the session.",
                    ),
                    (
                        Mode::Demo,
                        "Simulation",
                        "Center on Nashville International (KBNA).",
                    ),
                ]
                .into_iter()
                .enumerate()
                {
                    let cy = top + 16. + i as f32 * 32.;
                    let active = map.source == mode;
                    let color = source_color(mode);
                    if active {
                        p.rect_filled(rect(x, cy - 15., body.width(), 30.), 7., tint(color));
                    }
                    label(
                        &p,
                        x + 10.,
                        cy,
                        title,
                        17.,
                        if active { color } else { SOFT },
                    );
                    label(&p, x + 109., cy, text, 16., if active { INK } else { SOFT });
                }
            }
            Center::Coordinates => {
                for (i, (title, field, limit)) in [
                    ("Latitude", &mut self.lat, 90.),
                    ("Longitude", &mut self.lon, 180.),
                ]
                .into_iter()
                .enumerate()
                {
                    let left = x + i as f32 * 258.;
                    let response = ui.put(
                        rect(left, top + 26., 246., 38.),
                        TextEdit::singleline(&mut field.text)
                            .font(FontId::monospace(16.))
                            .margin(Margin::symmetric(10, 8))
                            .char_limit(24),
                    );
                    if response.changed() {
                        field.parse(limit);
                    }
                    if response.lost_focus() {
                        field.format();
                    }
                    label(
                        &p,
                        left,
                        top + 9.,
                        title,
                        16.,
                        if field.value.is_some() { SOFT } else { CAUTION },
                    );
                }
            }
            Center::Address => {
                if !self.place(ui, body, &mut map.search) {
                    return;
                }
            }
        }
        self.draw_preview(ui, map, body, waiting);
    }

    fn place(&mut self, ui: &mut Ui, body: Rect, search: &mut Search) -> bool {
        let action = rect(body.right() - 100., body.top() + 9., 100., 40.);
        if let Some(hit) = &self.selected {
            let mut job =
                text::LayoutJob::simple(hit.name.clone(), FontId::proportional(19.), INK, 392.);
            job.wrap.max_rows = 2;
            let galley = ui.painter().layout_job(job);
            let pos = body.left_top() + vec2(0., (46. - galley.size().y) * 0.5);
            ui.interact(
                Rect::from_min_size(pos, galley.size()),
                ui.id().with("place-name"),
                Sense::hover(),
            )
            .on_hover_text(&hit.name);
            ui.painter().galley(pos, galley, INK);
            if ui.put(action, Button::new("Change")).clicked() {
                self.previous = self.selected.take();
                self.focus_search = true;
                return false;
            }
            return true;
        }

        if self.previous.is_some()
            && ui
                .put(
                    rect(body.right() - 92., body.top() - 91., 92., 32.),
                    Button::new("Back"),
                )
                .clicked()
        {
            self.selected = self.previous.take();
            return false;
        }
        let mut region = ui.new_child(UiBuilder::new().max_rect(body).id_salt("map-search"));
        if let Some(hit) = search.show(
            &mut region,
            &mut self.query,
            std::mem::take(&mut self.focus_search),
        ) {
            if hit.airport {
                self.range = 3.;
            } else if self.previous.as_ref().is_some_and(|p| p.airport) && self.range == 3. {
                self.range = 45.;
            }
            self.previous = None;
            self.selected = Some(hit);
        }
        false
    }

    fn draw_preview(&mut self, ui: &Ui, map: &Map, body: Rect, waiting: bool) {
        let (x, top) = (body.left(), body.top());
        let p = ui.painter().clone();
        let preview = rect(x, top + 78., body.width(), 202.);
        p.rect_filled(preview, 7., rgb(12, 23, 30));
        if let Some(point) = self.target(map).filter(|_| !waiting) {
            let view = View {
                center: point,
                range: self.range,
                area: preview,
                layers: self.layers,
            };
            if self.preview.as_ref().is_none_or(|cache| cache.view != view) {
                self.preview = Some(ATLAS.background(view));
            }
            draw_base(
                ui,
                &ui.painter_at(preview),
                self.preview.as_ref().unwrap(),
                None,
            );
            crosshair(&p, preview.center(), 12.);
            if self.choice != Center::Coordinates {
                let text = format!("{:.5}°   {:.5}°", point[0], point[1]);
                if self.choice == Center::Address {
                    mono(&p, x, top + 59., text, 15., MAP_ACCENT);
                } else {
                    p.rect_filled(rect(x + 6., preview.bottom() - 32., 232., 26.), 4., BG);
                    mono(&p, x + 14., preview.bottom() - 19., text, 14., MAP_ACCENT);
                }
            }
        } else {
            let (message, detail) = if waiting {
                (
                    "Waiting for the first aircraft position",
                    "The preview will appear when a live position arrives.",
                )
            } else {
                (
                    "Use decimal degrees from −90 to 90 and −180 to 180.",
                    "Enter negative values for south and west.",
                )
            };
            for (offset, text, color) in [(-15., message, INK), (15., detail, SOFT)] {
                p.text(
                    preview.center() + vec2(0., offset),
                    Align2::CENTER_CENTER,
                    text,
                    FontId::proportional(16.),
                    color,
                );
            }
        }
        p.rect_stroke(preview, 7., (1., EDGE), StrokeKind::Inside);
    }

    fn radius(&mut self, ui: &mut Ui, area: Rect) {
        let (x, y) = (area.left(), area.top());
        label(ui.painter(), x, y + 17., "Radius", 22., INK);
        let mut slider = ui.new_child(UiBuilder::new().max_rect(rect(x + 80., y, 424., 36.)));
        slider.spacing_mut().slider_width = 300.;
        slider.spacing_mut().interact_size = vec2(100., 34.);
        slider.add(
            Slider::new(&mut self.range, 1.0..=350.)
                .logarithmic(true)
                .suffix(" NM")
                .max_decimals(1),
        );
        for (i, (radius, title)) in [
            (3., "Airport  ·  3 NM"),
            (45., "Local  ·  45 NM"),
            (150., "Region  ·  150 NM"),
        ]
        .into_iter()
        .enumerate()
        {
            if option(
                ui,
                rect(x + 171. * i as f32, y + 43., 162., 38.),
                title,
                self.range == radius,
            ) {
                self.range = radius;
            }
        }
    }
}

fn crosshair(p: &Painter, center: Pos2, radius: f32) {
    p.circle_stroke(center, radius * 0.67, (1.5, MAP_ACCENT));
    p.circle_filled(center, 2., MAP_ACCENT);
    for dir in [Vec2::X, Vec2::Y, -Vec2::X, -Vec2::Y] {
        p.line_segment(
            [center + dir * radius * 0.46, center + dir * radius],
            (1.5, MAP_ACCENT),
        );
    }
}

fn option(ui: &mut Ui, area: Rect, title: &str, selected: bool) -> bool {
    let mut button = Button::new(title);
    if selected {
        button = Button::new(RichText::new(title).color(MAP_ACCENT))
            .fill(tint(MAP_ACCENT))
            .stroke((1., MAP_ACCENT));
    }
    ui.put(area, button).clicked()
}

impl Layers {
    fn show(&mut self, ui: &mut Ui, area: Rect, range: f32) {
        let p = ui.painter().clone();
        let (x, y) = (area.left(), area.top());
        label(&p, x, y + 15., "Layers", 23., INK);
        if ui
            .put(
                rect(area.right() - 91., y - 2., 91., 34.),
                Button::new("Reset"),
            )
            .on_hover_text("Restore default layers")
            .clicked()
        {
            *self = Self::default();
        }
        let mut top = y + 39.;
        for (group, rows) in [
            (
                "AVIATION",
                vec![
                    (
                        "Airports",
                        &mut self.airports,
                        None,
                        "Zoom in to reveal smaller airports.",
                    ),
                    (
                        "Runways",
                        &mut self.runways,
                        Some(30.),
                        "Zoom in for runway numbers. Hover on the main map for runway length.",
                    ),
                ],
            ),
            (
                "GEOGRAPHY",
                vec![
                    (
                        "Countries & states",
                        &mut self.borders,
                        None,
                        "Country borders and state or province lines.",
                    ),
                    (
                        "US counties",
                        &mut self.counties,
                        Some(110.),
                        "County boundaries in the United States.",
                    ),
                    (
                        "Cities",
                        &mut self.cities,
                        None,
                        "City names and locations.",
                    ),
                    (
                        "Roads",
                        &mut self.roads,
                        Some(170.),
                        "Main roads in North America.",
                    ),
                    (
                        "Rivers & lakes",
                        &mut self.water,
                        None,
                        "Rivers and lake outlines.",
                    ),
                ],
            ),
            (
                "REFERENCE",
                vec![
                    (
                        "Range rings",
                        &mut self.rings,
                        None,
                        "Distance from the map center in nautical miles.",
                    ),
                    ("Grid", &mut self.grid, None, "Square reference grid."),
                ],
            ),
        ] {
            mono(&p, x, top + 11., group, 13., MAP_ACCENT);
            top += 26.;
            for (title, enabled, limit, help) in rows {
                let area = rect(x, top, area.width(), 37.);
                let response = hit(ui, area, title).on_hover_text(help);
                if response.clicked() {
                    *enabled = !*enabled;
                }
                if response.hovered() || response.has_focus() {
                    p.rect_filled(area, 7., CONTROL);
                }
                let y = area.center().y;
                label(&p, x + 8., y, title, 18., if *enabled { INK } else { SOFT });
                if let Some(max) = limit {
                    right(
                        &p,
                        area.right() - 62.,
                        y,
                        format!("≤ {max} NM"),
                        12.,
                        if range > max { DIM } else { SOFT },
                    );
                }
                let center = pos2(area.right() - 26., y);
                p.rect_filled(
                    Rect::from_center_size(center, vec2(38., 21.)),
                    11.,
                    if *enabled { MAP_ACCENT } else { EDGE },
                );
                p.circle_filled(
                    center + vec2(if *enabled { 8. } else { -8. }, 0.),
                    7.5,
                    if *enabled { BG } else { SOFT },
                );
                top += 37.;
            }
            top += 7.;
        }
    }
}

impl Map {
    pub fn restore(&mut self, prefs: &MapPreferences) {
        self.layers = prefs.layers;
        self.range = prefs.radius_nm;
        self.location = None;
        self.auto_range = None;
        (self.choice, self.center) = match &prefs.center {
            SavedCenter::Auto => {
                self.auto_range = Some(self.range);
                (Center::Auto, self.anchor.unwrap_or(HOME))
            }
            SavedCenter::Coordinates(p) => (Center::Coordinates, *p),
            SavedCenter::Place(hit) => {
                self.location = Some(hit.clone());
                (Center::Address, hit.point)
            }
        };
    }

    pub fn settings(&mut self, ctx: &Context) -> Option<MapPreferences> {
        let mut dialog = self.dialog.take()?;
        let modal = Modal::new(Id::new("map-settings"))
            .backdrop_color(Color32::from_black_alpha(172))
            .frame(
                Frame::NONE
                    .fill(PANEL)
                    .stroke((1., EDGE))
                    .corner_radius(14.)
                    .inner_margin(24),
            )
            .show(ctx, |ui| {
                ui.style_mut()
                    .text_styles
                    .insert(TextStyle::Button, FontId::proportional(17.));
                ui.style_mut()
                    .text_styles
                    .insert(TextStyle::Body, FontId::proportional(16.));
                ui.style_mut()
                    .text_styles
                    .insert(TextStyle::Monospace, FontId::monospace(15.));
                dialog.controls(ui, self)
            });
        match modal.inner {
            Some(true) => return dialog.apply(self),
            None if !modal.should_close() => self.dialog = Some(dialog),
            _ => {}
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coordinate_display_rounds_only_the_text() {
        let mut map = Map::new(Mode::Demo);
        map.center = [36.123456789, -86.987654321];
        map.choice = Center::Coordinates;
        let mut draft = SettingsDialog::new(&map);
        assert_eq!(draft.lat.text, "36.12346");
        assert_eq!(draft.lon.text, "-86.98765");
        assert_eq!(draft.target(&map), Some(map.center));
        draft.lat.text = "-0.000001".into();
        draft.lat.parse(90.);
        draft.lat.format();
        assert_eq!(draft.lat.text, "0.00000");
        draft.apply(&mut map).unwrap();
        assert_eq!(map.center, [-0.000001, -86.987654321]);
    }

    #[test]
    fn coordinate_limits_and_session_center() {
        let mut map = Map::new(Mode::Demo);
        let mut draft = SettingsDialog::new(&map);
        draft.choice = Center::Coordinates;
        let mut coordinates = |lat: &str, lon: &str| {
            draft.lat.text = lat.into();
            draft.lon.text = lon.into();
            draft.lat.parse(90.);
            draft.lon.parse(180.);
            draft.target(&map)
        };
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
        assert_eq!(coordinates("35", "-86"), Some([35., -86.]));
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
    fn restore_resolved_place_and_auto_without_search_history_or_traffic() {
        let mut map = Map::new(Mode::Demo);
        let mut draft = SettingsDialog::new(&map);
        draft.choice = Center::Address;
        draft.query = "private query".into();
        let place = Hit {
            name: "Selected place".into(),
            point: [47., 19.],
            airport: false,
        };
        draft.selected = Some(place.clone());
        draft.range = 17.;
        draft.layers.roads = false;
        let saved = serde_json::to_string(&draft.apply(&mut map).unwrap()).unwrap();
        assert!(!saved.contains("private query"));
        let mut restored = Map::new(Mode::Off);
        restored.restore(&serde_json::from_str(&saved).unwrap());
        restored.reset(Mode::Live);
        assert_eq!(restored.center, place.point);
        assert_eq!(restored.location, Some(place));
        assert_eq!(restored.range, 17.);
        assert!(!restored.layers.roads);
        let mut auto = SettingsDialog::new(&restored);
        auto.choice = Center::Auto;
        restored.anchor = Some([21., -11.]);
        let saved = auto.apply(&mut restored).unwrap();
        let mut fresh = Map::new(Mode::Off);
        fresh.restore(&saved);
        fresh.reset(Mode::Live);
        assert_eq!(fresh.range, 17.);
        assert_eq!(fresh.anchor, None);
        assert!(fresh.location.is_none());
        assert!(fresh.choice == Center::Auto);
        assert_eq!(fresh.center, HOME);
    }

    #[test]
    fn map_dialog_search_select_and_cancel_at_minimum_width() {
        let ctx = Context::default();
        theme::apply(&ctx);
        let mut map = Map::new(Mode::Off);
        let traffic = &mut Traffic::default();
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
        let click = |map: &mut Map, traffic: &mut Traffic, caption: &str| {
            frame(map, traffic, vec![]);
            let output = frame(map, traffic, vec![]);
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
            assert!(pos.y < 720.);
            for pressed in [true, false] {
                frame(
                    map,
                    traffic,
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
        click(&mut map, traffic, "Map…");
        click(&mut map, traffic, "Place or address");
        frame(&mut map, traffic, vec![Event::Text("kbna".into())]);
        let kbna = &ATLAS.search("kbna")[0].name;
        click(&mut map, traffic, kbna);
        click(&mut map, traffic, "Change");
        click(&mut map, traffic, "Apply");
        assert!(map.dialog_open());
        click(&mut map, traffic, "Back");
        click(&mut map, traffic, "Change");
        frame(&mut map, traffic, vec![]);
        frame(&mut map, traffic, vec![Event::Text("bna".into())]);
        assert_eq!(map.dialog.as_ref().unwrap().query, "bna");
        click(&mut map, traffic, kbna);
        click(&mut map, traffic, "US counties");
        click(&mut map, traffic, "Apply");
        assert!(!map.dialog_open());
        assert_eq!(map.center, HOME);
        assert_eq!(map.range, 3.);
        assert!(map.layers.counties);
        click(&mut map, traffic, "Map…");
        click(&mut map, traffic, "Auto");
        click(&mut map, traffic, "Cancel");
        assert_eq!(map.range, 3.);
        assert!(map.choice == Center::Address);
    }
}
