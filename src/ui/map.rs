mod atlas;
mod search;
mod settings;

use super::*;
use atlas::{Atlas, Background, View};
use search::{Hit, Search};
pub(super) use settings::MapPreferences;
use settings::{Center, Layers, SettingsDialog};
use std::sync::LazyLock;

static ATLAS: LazyLock<Atlas> = LazyLock::new(Atlas::new);

fn default_range(mode: Mode) -> f32 {
    if mode == Mode::Live { 85. } else { 45. }
}

pub struct Map {
    center: Point,
    range: f32,
    source: Mode,
    choice: Center,
    anchor: Option<Point>,
    layers: Layers,
    cached: Option<Background>,
    dialog: Option<SettingsDialog>,
    search: Search,
    location: Option<Hit>,
    auto_range: Option<f32>,
}
impl Map {
    pub fn new(mode: Mode) -> Self {
        LazyLock::force(&ATLAS);
        Self {
            center: HOME,
            range: default_range(mode),
            source: mode,
            choice: Center::Auto,
            anchor: None,
            layers: Layers::default(),
            cached: None,
            dialog: None,
            search: Search::default(),
            location: None,
            auto_range: None,
        }
    }
    pub fn dialog_open(&self) -> bool {
        self.dialog.is_some()
    }
    pub fn reset(&mut self, mode: Mode) {
        self.source = mode;
        self.anchor = None;
        if self.choice == Center::Auto {
            self.center = HOME;
            self.range = self.auto_range.unwrap_or_else(|| default_range(mode));
        }
    }
    pub fn auto(&mut self, t: &Traffic) {
        if self.source == Mode::Live
            && self.anchor.is_none()
            && let Some(pos) = t.tracks.values().find_map(|t| t.data.pos)
        {
            self.anchor = Some(pos);
            if self.choice == Center::Auto {
                self.center = pos;
            }
        }
    }
    fn fit(&mut self, t: &Traffic) {
        let pts: Vec<_> = t.tracks.values().filter_map(|t| t.data.pos).collect();
        if pts.is_empty() {
            return;
        }
        let base = pts[0][1];
        let n = pts.len() as f64;
        self.center = [
            pts.iter().map(|p| p[0]).sum::<f64>() / n,
            longitude(base + pts.iter().map(|p| longitude(p[1] - base)).sum::<f64>() / n),
        ];
        self.range = pts
            .iter()
            .map(|v| {
                ((v[0] - self.center[0])
                    .abs()
                    .max(longitude(v[1] - self.center[1]).abs() * 0.55)
                    * 78.) as f32
            })
            .fold(25., f32::max)
            .min(350.);
        self.choice = Center::Coordinates;
    }
    pub fn draw(&mut self, ui: &Ui, r: Rect, t: &mut Traffic, filter: usize, links: Links) {
        let p = panel(ui, r);
        let x = r.left();
        let y = r.top();
        label(&p, x + 15., y + 20., "Airspace", 20., INK);
        let count = t
            .tracks
            .iter()
            .filter(|(k, t)| t.data.pos.is_some() && (filter == 0 || filter == k.0 + 1))
            .count();
        mono(&p, x + 104., y + 21., format!("{count} MAPPED"), 11., SOFT);
        for (slot, &i) in links.indices().iter().enumerate() {
            let at = pos2(x + 210. + 82. * slot as f32, y + 21.);
            let color = if filter == 0 || filter == i + 1 {
                LINKS[i]
            } else {
                DIM
            };
            dot(&p, at, color);
            mono(&p, at.x + 11., at.y, BANDS[i].link(), 12., color);
        }
        let last = r.right() - 12.;
        if button(
            ui,
            rect(last - 211., y + 7., 72., 26.),
            "Map…",
            self.dialog_open(),
        ) {
            self.dialog = Some(SettingsDialog::new(self));
        }
        if button(ui, rect(last - 131., y + 7., 55., 26.), "Fit all", false) {
            self.fit(t)
        }
        if button(ui, rect(last - 68., y + 7., 30., 26.), "−", false) {
            self.range *= 1.35
        }
        if button(ui, rect(last - 30., y + 7., 30., 26.), "+", false) {
            self.range /= 1.35
        }
        let area = rect(x + 1., y + 41., r.width() - 2., r.height() - 42.);
        let p = ui.painter_at(area);
        p.rect_filled(area, 4., rgb(12, 23, 30));
        let mid = area.center();
        let response = ui.interact(area, ui.id().with("map"), Sense::click_and_drag());
        if response.hovered() {
            let zoom = ui.input(|i| i.zoom_delta() * (i.smooth_scroll_delta.y * 0.003).exp());
            self.range /= zoom;
        }
        self.range = self.range.clamp(1., 350.);
        let mut view = View {
            center: self.center,
            range: self.range,
            area,
            layers: self.layers,
        };
        if response.dragged() {
            self.center = view.pan(response.drag_delta());
            view.center = self.center;
            self.choice = Center::Coordinates;
        }
        let [lat, lon] = self.center;
        let screen = |pt| view.screen(pt);
        if self.cached.as_ref().is_none_or(|cache| cache.view != view) {
            self.cached = Some(ATLAS.background(view));
        }
        draw_base(ui, &p, self.cached.as_ref().unwrap(), response.hover_pos());
        for axis in [Vec2::X, Vec2::Y] {
            line(&p, mid - axis * 8., mid + axis * 8., SOFT)
        }
        let mut positions: Vec<_> = t
            .tracks
            .iter()
            .filter_map(|(&k, t)| Some((k, t, screen(t.data.pos?))))
            .filter(|(k, _, a)| area.contains(*a) && (filter == 0 || filter == k.0 + 1))
            .collect();
        positions.sort_by_key(|(k, _, _)| Some(*k) != t.selected);
        let mut labels = vec![];
        let mut pick = None;
        let pointer = response.hover_pos();
        for &(k, tr, a) in &positions {
            let selected = Some(k) == t.selected;
            let c = LINKS[k.0].gamma_multiply(if tr.latest.at.elapsed().as_secs() > 15 {
                0.5
            } else {
                1.
            });
            let dir = Vec2::angled((tr.data.course.unwrap_or(0) as f32 - 90.).to_radians());
            let mut last = a;
            for (i, pt) in tr.path.iter().rev().enumerate() {
                let b = screen(*pt);
                if last.distance(b) < area.width() * 0.4 {
                    line(&p, last, b, c.gamma_multiply(0.7 - 0.005 * i as f32))
                }
                last = b;
            }
            let best = [
                (12., -30.),
                (12., 6.),
                (-78., -31.),
                (-78., 6.),
                (-33., -48.),
                (-33., 19.),
            ]
            .into_iter()
            .map(|(dx, dy)| rect(a.x + dx, a.y + dy, 66., 29.))
            .find(|b| {
                area.contains_rect(*b)
                    && !labels.iter().any(|l: &Rect| l.intersects(*b))
                    && !positions
                        .iter()
                        .any(|(_, _, pt)| b.expand(9.).contains(*pt))
            });
            let hovered = pointer
                .is_some_and(|pt| a.distance(pt) < 13. || best.is_some_and(|b| b.contains(pt)));
            if hovered {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                if response.clicked() {
                    pick = Some(k)
                }
            }
            if let Some(b) = best {
                labels.push(b);
                line(&p, a, b.center(), c.gamma_multiply(0.5));
                p.rect_filled(b, 2., Color32::from_rgba_unmultiplied(10, 20, 27, 220));
                mono(
                    &p,
                    b.left() + 4.,
                    b.top() + 7.,
                    tr.name(),
                    12.,
                    if selected || hovered { INK } else { c },
                );
                mono(
                    &p,
                    b.left() + 4.,
                    b.top() + 21.,
                    format!("{} ft", number(tr.data.altitude)),
                    11.,
                    SOFT,
                );
            }
            p.circle_filled(a, 11., rgb(12, 23, 30));
            if selected || hovered {
                p.circle_stroke(
                    a,
                    14.,
                    (
                        if selected { 2. } else { 1. },
                        if selected { FOCUS } else { SOFT },
                    ),
                );
            }
            if tr.data.course.is_some() {
                let side = vec2(-dir.y, dir.x);
                for sign in [-1., 1.] {
                    let pts = |arr: &[(f32, f32)]| {
                        arr.iter()
                            .map(|&(x, y)| a + dir * x + side * y * sign)
                            .collect()
                    };
                    for vertices in [
                        pts(&[(10., 0.), (7., 1.5), (-8., 1.), (-9., 0.)]),
                        pts(&[(4., 0.), (-2., 9.), (-4., 9.), (-1., 0.)]),
                        pts(&[(-5., 0.), (-8., 4.), (-9., 4.), (-8., 0.)]),
                    ] {
                        p.add(Shape::convex_polygon(vertices, c, Stroke::NONE));
                    }
                }
            } else {
                p.circle_stroke(a, 5., (2., c));
            }
        }
        if let Some(k) = pick {
            t.select(k)
        }
        let north = pos2(area.right() - 24., area.top() + 26.);
        p.text(
            north - vec2(0., 9.),
            Align2::CENTER_CENTER,
            "N",
            FontId::monospace(12.),
            INK,
        );
        p.add(Shape::convex_polygon(
            vec![north, north + vec2(-5., 14.), north + vec2(5., 14.)],
            SOFT,
            Stroke::NONE,
        ));
        let info =
            if self.choice == Center::Auto && self.source == Mode::Live && self.anchor.is_none() {
                "AWAITING FIRST POSITION".to_owned()
            } else {
                format!("{lat:.4}°   {lon:.4}°")
            };
        mono(&p, area.left() + 12., area.bottom() - 16., info, 11., SOFT);
        right(
            &p,
            area.right() - 12.,
            area.bottom() - 16.,
            format!("±{:.1} NM", self.range),
            11.,
            SOFT,
        );
    }
}

fn draw_base(ui: &Ui, p: &Painter, background: &Background, pointer: Option<Pos2>) {
    let View {
        area,
        range,
        layers,
        ..
    } = background.view;
    let mid = area.center();
    let scale = area.height() * 0.5 / range;
    p.extend(background.shapes.iter().cloned());
    if layers.grid {
        for i in -15..=15 {
            let a = mid + vec2(i as f32 * 62., 0.);
            let b = mid + vec2(0., i as f32 * 62.);
            line(
                p,
                pos2(a.x, area.top()),
                pos2(a.x, area.bottom()),
                Color32::from_white_alpha(9),
            );
            line(
                p,
                pos2(area.left(), b.y),
                pos2(area.right(), b.y),
                Color32::from_white_alpha(9),
            );
        }
    }
    if layers.rings {
        let step = [0.5, 1., 2., 5., 10., 15., 20., 25., 50., 75., 100., 150.]
            .into_iter()
            .find(|s| *s >= range / 3.5)
            .unwrap_or(150.);
        for i in 1..=4 {
            let radius = scale * step * i as f32;
            let color = rgb(48, 77, 84);
            p.circle_stroke(mid, radius, (1., color));
            for j in 0..72 {
                let dir = Vec2::angled(j as f32 * std::f32::consts::TAU / 72.);
                p.line_segment(
                    [
                        mid + dir * radius,
                        mid + dir * (radius - if j % 3 == 0 { 5. } else { 2. }),
                    ],
                    (1., color),
                );
            }
            let at = mid + vec2(0., radius);
            if at.y < area.bottom() - 12. {
                p.rect_filled(
                    Rect::from_center_size(at, vec2(49., 14.)),
                    2.,
                    rgb(12, 23, 30),
                );
                p.text(
                    at,
                    Align2::CENTER_CENTER,
                    format!("{} NM", step * i as f32),
                    FontId::monospace(10.),
                    SOFT,
                );
            }
        }
    }
    ATLAS.draw_places(ui, p, background, pointer);
}
