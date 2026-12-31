use super::*;

struct Path {
    layer: usize,
    bounds: Rect,
    points: Vec<Pos2>,
}
struct Place {
    point: Pos2,
    name: String,
    airport: bool,
}
pub struct Map {
    paths: Vec<Path>,
    places: Vec<Place>,
    center: Point,
    range: f32,
    auto_center: bool,
    cached: Option<(Point, Rect, f32, Vec<Shape>)>,
}
impl Map {
    pub fn new(mode: Mode) -> Self {
        let mut data = &include_bytes!("../../assets/earth.bin")[..];
        let mut paths = vec![];
        let mut places = vec![];
        while !data.is_empty() {
            let layer = data[0] as usize;
            let n = u16::from_le_bytes([data[1], data[2]]) as usize;
            data = &data[3..];
            let mut point = || {
                let x = f32::from_le_bytes(data[..4].try_into().unwrap());
                let y = f32::from_le_bytes(data[4..8].try_into().unwrap());
                data = &data[8..];
                pos2(x, y)
            };
            if layer >= 5 {
                let point = point();
                let name = String::from_utf8_lossy(&data[..n]).to_string();
                places.push(Place {
                    point,
                    name,
                    airport: layer == 6,
                });
                data = &data[n..];
            } else {
                let points = (0..n).map(|_| point()).collect::<Vec<_>>();
                paths.push(Path {
                    layer,
                    bounds: Rect::from_points(&points),
                    points,
                });
            }
        }
        Self {
            paths,
            places,
            center: HOME,
            range: 45.,
            auto_center: mode == Mode::Live,
            cached: None,
        }
    }
    pub fn reset(&mut self, mode: Mode) {
        self.auto_center = mode == Mode::Live;
        self.center = HOME;
        self.range = if self.auto_center { 85. } else { 45. };
    }
    pub fn auto(&mut self, t: &Traffic) {
        if self.auto_center
            && let Some(pos) = t.tracks.values().find_map(|t| t.data.pos)
        {
            self.center = pos;
            self.auto_center = false;
        }
    }
    fn fit(&mut self, t: &Traffic) {
        let pts: Vec<_> = t.tracks.values().filter_map(|t| t.data.pos).collect();
        if pts.is_empty() {
            return;
        }
        let mid = |i: usize| pts.iter().map(|p| p[i]).sum::<f64>() / pts.len() as f64;
        self.center = [mid(0), mid(1)];
        self.range = pts
            .iter()
            .map(|v| {
                ((v[0] - self.center[0])
                    .abs()
                    .max((v[1] - self.center[1]).abs() * 0.55)
                    * 78.) as f32
            })
            .fold(25., f32::max)
            .min(350.);
        self.auto_center = false;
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
        self.range = self.range.clamp(3., 350.);
        let scale = area.height() * 0.5 / self.range;
        let sx = scale * 60. * (self.center[0] as f32).to_radians().cos().max(0.05);
        let sy = scale * 60.;
        if response.dragged() {
            let d = response.drag_delta();
            self.center[0] = (self.center[0] + (d.y / sy) as f64).clamp(-85., 85.);
            self.center[1] = longitude(self.center[1] - (d.x / sx) as f64);
            self.auto_center = false;
        }
        let [lat, lon] = self.center;
        let origin = pos2(lon as f32, lat as f32);
        let project = |v: Pos2| mid + vec2((v.x - origin.x) * sx, (origin.y - v.y) * sy);
        let screen = |v: Point| project(pos2(v[1] as f32, v[0] as f32));
        let view = Rect::from_center_size(origin, vec2(area.width() / sx, area.height() / sy));
        if !matches!(&self.cached,Some((center,a,z,_)) if *center==self.center && *a==area && *z==self.range)
        {
            let mut shapes = vec![];
            let colors = [
                rgb(38, 56, 65),
                rgb(32, 72, 88),
                rgb(32, 72, 88),
                rgb(53, 88, 103),
                rgb(58, 75, 84),
            ];
            for path in &self.paths {
                if !view.intersects(path.bounds) || (path.layer == 0 && self.range > 170.) {
                    continue;
                }
                shapes.push(Shape::line(
                    path.points.iter().copied().map(project).collect(),
                    Stroke::new(
                        if matches!(path.layer, 1 | 2) {
                            1.6_f32
                        } else {
                            1.0_f32
                        },
                        colors[path.layer],
                    ),
                ));
            }
            self.cached = Some((self.center, area, self.range, shapes));
        }
        p.extend(self.cached.as_ref().unwrap().3.iter().cloned());
        for i in -15..=15 {
            let a = mid + vec2(i as f32 * 62., 0.);
            let b = mid + vec2(0., i as f32 * 62.);
            line(
                &p,
                pos2(a.x, area.top()),
                pos2(a.x, area.bottom()),
                Color32::from_white_alpha(9),
            );
            line(
                &p,
                pos2(area.left(), b.y),
                pos2(area.right(), b.y),
                Color32::from_white_alpha(9),
            );
        }
        let mut occupied = vec![];
        for place in &self.places {
            if !view.contains(place.point) {
                continue;
            }
            let a = project(place.point);
            if place.airport {
                p.rect_stroke(
                    Rect::from_center_size(a, Vec2::splat(8.)),
                    1.,
                    (1., SOFT),
                    StrokeKind::Inside,
                );
                mono(&p, a.x + 7., a.y, &place.name, 11., SOFT);
            } else if !occupied.iter().any(|b: &Pos2| b.distance(a) < 50.) {
                p.circle_filled(a, 2., DIM);
                label(&p, a.x + 5., a.y, place.name.to_uppercase(), 12., DIM);
                occupied.push(a);
            }
        }
        let step = [1., 2., 5., 10., 15., 20., 25., 50., 75., 100., 150.]
            .into_iter()
            .find(|s| *s >= self.range / 3.5)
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
                    format!("{:.0} NM", step * i as f32),
                    FontId::monospace(10.),
                    SOFT,
                );
            }
        }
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
        let info = if self.auto_center {
            "AWAITING FIRST POSITION".to_owned()
        } else {
            format!("{lat:.4}°   {lon:.4}°")
        };
        mono(&p, area.left() + 12., area.bottom() - 16., info, 11., SOFT);
        right(
            &p,
            area.right() - 12.,
            area.bottom() - 16.,
            format!("±{:.0} NM", self.range),
            11.,
            SOFT,
        );
    }
}
