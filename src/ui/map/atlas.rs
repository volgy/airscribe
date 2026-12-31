use super::*;
use serde::Deserialize;
use std::io::Read;

#[derive(Deserialize)]
struct Detail {
    borders: Vec<Vec<[f32; 2]>>,
    counties: Vec<Vec<[f32; 2]>>,
    airports: Vec<Airport>,
}

#[derive(Deserialize)]
struct Runway {
    a: Point,
    b: Point,
    low: String,
    high: String,
    length: u32,
    width: u32,
}

#[derive(Deserialize)]
struct Airport {
    code: String,
    iata: String,
    name: String,
    region: String,
    pos: Point,
    rank: u8,
    runways: Vec<Runway>,
}

struct Path {
    layer: usize,
    bounds: Rect,
    points: Vec<Pos2>,
}

struct City {
    point: Pos2,
    name: String,
}

pub(super) struct Atlas {
    paths: Vec<Path>,
    cities: Vec<City>,
    airports: Vec<Airport>,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct View {
    pub center: Point,
    pub range: f32,
    pub area: Rect,
    pub layers: Layers,
}
impl View {
    fn sy(self) -> f32 {
        self.area.height() * 30. / self.range
    }
    fn sx(self) -> f32 {
        self.sy() * (self.center[0] as f32).to_radians().cos().max(0.05)
    }
    pub fn screen(self, pt: Point) -> Pos2 {
        self.area.center()
            + vec2(
                longitude(pt[1] - self.center[1]) as f32 * self.sx(),
                (self.center[0] - pt[0]) as f32 * self.sy(),
            )
    }
    pub fn pan(self, delta: Vec2) -> Point {
        [
            (self.center[0] + (delta.y / self.sy()) as f64).clamp(-90., 90.),
            longitude(self.center[1] - (delta.x / self.sx()) as f64),
        ]
    }
}

pub(super) struct Background {
    pub view: View,
    pub shapes: Vec<Shape>,
    cities: Vec<usize>,
    airports: Vec<usize>,
}

impl Atlas {
    pub fn new() -> Self {
        let mut data = &include_bytes!("../../../assets/earth.bin")[..];
        let mut paths = vec![];
        let mut cities = vec![];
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
                // The larger OurAirports catalogue replaces the old airport labels.
                if layer == 5 {
                    cities.push(City {
                        point,
                        name: String::from_utf8_lossy(&data[..n]).to_string(),
                    });
                }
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
        let mut json = Vec::new();
        flate2::read::GzDecoder::new(&include_bytes!("../../../assets/map-detail.json.gz")[..])
            .read_to_end(&mut json)
            .expect("map data");
        let detail: Detail = serde_json::from_slice(&json).expect("map detail");
        for (layer, lines) in [(5, detail.counties), (6, detail.borders)] {
            for line in lines {
                let points: Vec<_> = line.into_iter().map(|[x, y]| pos2(x, y)).collect();
                paths.push(Path {
                    layer,
                    bounds: Rect::from_points(&points),
                    points,
                });
            }
        }
        Self {
            paths,
            cities,
            airports: detail.airports,
        }
    }

    pub fn search(&self, query: &str) -> Vec<Hit> {
        let q = query.trim().to_lowercase();
        if q.len() < 2 {
            return vec![];
        }
        let mut results = vec![];
        for city in &self.cities {
            let name = city.name.to_lowercase();
            if name.contains(&q) {
                results.push((
                    if name == q {
                        1
                    } else if name.starts_with(&q) {
                        3
                    } else {
                        6
                    },
                    Hit {
                        name: city.name.clone(),
                        point: [city.point.y as f64, city.point.x as f64],
                        airport: false,
                    },
                ));
            }
        }
        for a in &self.airports {
            let code = a.code.to_ascii_lowercase();
            let score = if code == q || a.iata.eq_ignore_ascii_case(&q) {
                0
            } else if code.starts_with(&q) || a.iata.to_ascii_lowercase().starts_with(&q) {
                2 + a.rank
            } else if a.name.to_lowercase().contains(&q) {
                4 + a.rank
            } else {
                continue;
            };
            results.push((
                score,
                Hit {
                    name: format!("{}  ·  {}  ·  {}", a.code, a.name, a.region),
                    point: a.pos,
                    airport: true,
                },
            ));
        }
        results.sort_by_key(|v| v.0);
        results.into_iter().take(8).map(|(_, h)| h).collect()
    }

    pub fn background(&self, view: View) -> Background {
        let mut shapes = Vec::new();
        let l = view.layers;
        let visible = [
            l.roads && view.range <= 170.,
            l.water,
            l.water,
            true,
            l.borders,
            l.counties && view.range <= 110.,
            l.borders,
        ];
        let colors = [
            rgb(38, 56, 65),
            rgb(32, 72, 88),
            rgb(32, 72, 88),
            rgb(53, 88, 103),
            rgb(93, 110, 123),
            rgb(54, 68, 79),
            rgb(135, 150, 159),
        ];
        let [lat, lon] = view.center;
        let bounds = Rect::from_center_size(
            pos2(lon as f32, lat as f32),
            vec2(
                view.area.width() / view.sx(),
                view.area.height() / view.sy(),
            ),
        );
        let intersects = |b: Rect| {
            bounds.intersects(b)
                || (bounds.left() < -180. && bounds.intersects(b.translate(vec2(-360., 0.))))
                || (bounds.right() > 180. && bounds.intersects(b.translate(vec2(360., 0.))))
        };
        for path in &self.paths {
            if !visible[path.layer] || !intersects(path.bounds) {
                continue;
            }
            let mut strip = Vec::<Pos2>::new();
            for pt in &path.points {
                let at = view.screen([pt.y as f64, pt.x as f64]);
                if strip
                    .last()
                    .is_some_and(|prev| (at.x - prev.x).abs() > 180. * view.sx())
                {
                    add_path(
                        &mut shapes,
                        std::mem::take(&mut strip),
                        path.layer,
                        colors[path.layer],
                    );
                }
                strip.push(at);
            }
            add_path(&mut shapes, strip, path.layer, colors[path.layer]);
        }
        let mut cities = vec![];
        let mut airports = vec![];
        if l.cities {
            for (i, c) in self.cities.iter().enumerate() {
                if intersects(Rect::from_min_max(c.point, c.point)) {
                    cities.push(i);
                }
            }
        }
        if l.airports || l.runways {
            for (i, a) in self.airports.iter().enumerate() {
                if view.range > [350., 70., 15.][a.rank as usize] {
                    break;
                }
                if view
                    .area
                    .expand(6. * view.sy() / 60.)
                    .contains(view.screen(a.pos))
                {
                    airports.push(i);
                }
            }
        }
        Background {
            view,
            shapes,
            cities,
            airports,
        }
    }

    pub fn draw_places(&self, ui: &Ui, p: &Painter, bg: &Background, pointer: Option<Pos2>) {
        let v = bg.view;
        let mut occupied = vec![Rect::from_center_size(v.area.center(), Vec2::splat(17.))];
        let mut detail = None;
        let mut hover = None;
        for &index in &bg.airports {
            let airport = &self.airports[index];
            let at = v.screen(airport.pos);
            let mut strips = false;
            if v.layers.runways && v.range <= 30. {
                for r in &airport.runways {
                    let [a, b] = [v.screen(r.a), v.screen(r.b)];
                    let length = a.distance(b);
                    if length < 3. || !Rect::from_two_pos(a, b).expand(18.).intersects(v.area) {
                        continue;
                    }
                    strips = true;
                    let detailed = length > 35.;
                    let width = (r.width as f32 / 6076. * v.sy() / 60.)
                        .clamp(if detailed { 5. } else { 2. }, 12.);
                    let dir = (b - a).normalized();
                    let side = dir.rot90() * width * 0.5;
                    let hot = pointer.is_some_and(|pt| {
                        (a + dir * (pt - a).dot(dir).clamp(0., length)).distance(pt) < 6.
                    });
                    p.add(Shape::convex_polygon(
                        vec![a + side, b + side, b - side, a - side],
                        if hot { INK } else { rgb(114, 141, 158) },
                        (0.7, BG),
                    ));
                    if detailed {
                        p.extend(Shape::dashed_line(
                            &[a, b],
                            Stroke::new(1_f32, if hot { BG } else { INK }),
                            4.,
                            4.,
                        ));
                        for (end, out, id) in [(a, -dir, &r.low), (b, dir, &r.high)] {
                            if id.is_empty() {
                                continue;
                            }
                            let candidate = [
                                out * 16.,
                                out * 16. + dir.rot90() * 19.,
                                out * 16. - dir.rot90() * 19.,
                                out * 31.,
                                out * 26. + dir.rot90() * 28.,
                                out * 26. - dir.rot90() * 28.,
                                vec2(34., -17.),
                                vec2(-34., -17.),
                                vec2(34., 17.),
                                vec2(-34., 17.),
                            ];
                            let placement = candidate
                                .into_iter()
                                .map(|offset| Rect::from_center_size(end + offset, vec2(25., 14.)))
                                .find(|area| {
                                    v.area.contains_rect(*area)
                                        && !occupied.iter().any(|r| area.intersects(*r))
                                        && !airport.runways.iter().any(|strip| {
                                            let (x, y) = (v.screen(strip.a), v.screen(strip.b));
                                            let d = y - x;
                                            let t = ((area.center() - x).dot(d)
                                                / d.length_sq().max(0.01))
                                            .clamp(0., 1.);
                                            area.expand(2.).contains(x + d * t)
                                        })
                                });
                            if let Some(box_area) = placement {
                                occupied.push(box_area);
                                line(p, end, box_area.center(), DIM);
                                p.rect_filled(box_area, 2., BG);
                                p.text(
                                    box_area.center(),
                                    Align2::CENTER_CENTER,
                                    id,
                                    FontId::monospace(10.5),
                                    INK,
                                );
                            }
                        }
                    }
                    if hot {
                        hover = Some(format!(
                            "{}   {} / {}   {} ft\n{}",
                            airport.code, r.low, r.high, r.length, airport.name
                        ));
                    }
                }
            }
            if !v.layers.airports || !v.area.contains(at) {
                continue;
            }
            if strips && v.range <= 8. && detail.is_none() {
                detail = Some(airport);
            }
            if !strips {
                p.rect_stroke(
                    Rect::from_center_size(at, Vec2::splat(7.)),
                    1.,
                    (1., SOFT),
                    StrokeKind::Inside,
                );
            }
            if hover.is_none() && pointer.is_some_and(|pt| at.distance(pt) < 8.) {
                hover = Some(format!("{}   {}", airport.code, airport.name));
            }
            let offset = if at.distance(v.area.center()) < 9. {
                12.
            } else {
                7.
            };
            let text_area = Rect::from_min_size(
                at + vec2(offset, -7.),
                vec2(7. * airport.code.len() as f32, 14.),
            );
            if !occupied.iter().any(|r| text_area.intersects(*r)) && (!strips || v.range > 8.) {
                mono(p, text_area.left(), at.y, &airport.code, 11., SOFT);
                occupied.push(text_area.expand(3.));
            }
        }
        for &i in &bg.cities {
            let city = &self.cities[i];
            let at = v.screen([city.point.y as f64, city.point.x as f64]);
            let rect = Rect::from_min_size(
                at + vec2(-2., -7.),
                vec2(8. + city.name.len() as f32 * 6.5, 14.),
            );
            if !occupied.iter().any(|r| rect.intersects(*r)) {
                p.circle_filled(at, 2., DIM);
                label(p, at.x + 5., at.y, city.name.to_uppercase(), 12., DIM);
                occupied.push(rect.expand(6.));
            }
        }
        if let Some(a) = detail {
            let pos = v.area.left_top() + vec2(11., 10.);
            let galley = p.layout_no_wrap(
                format!("{}    {}", a.code, a.name),
                FontId::proportional(14.),
                INK,
            );
            let area = Rect::from_min_size(pos, galley.size());
            p.rect_filled(area.expand(4.), 3., BG);
            p.galley(pos, galley, INK);
        }
        if let Some(hint) = hover {
            egui::show_tooltip_at_pointer(ui.ctx(), ui.layer_id(), ui.id().with("airport"), |ui| {
                ui.label(hint)
            });
        }
    }
}

fn add_path(shapes: &mut Vec<Shape>, points: Vec<Pos2>, layer: usize, color: Color32) {
    if points.len() < 2 {
        return;
    }
    let width: f32 = match layer {
        1 | 2 => 1.6,
        4 => 1.4,
        6 => 2.,
        _ => 1.,
    };
    shapes.push(Shape::line(points, Stroke::new(width, color)));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn offline_lookup_and_layer_visibility() {
        let kbna = &ATLAS.search("bna")[0];
        assert_eq!(kbna.point, HOME);
        assert!(kbna.airport);
        assert!(!ATLAS.search("nashv")[0].airport);
        let mut v = View {
            center: HOME,
            range: 3.,
            area: rect(0., 0., 600., 400.),
            layers: Layers::default(),
        };
        let detail = ATLAS.background(v);
        let airport = detail
            .airports
            .iter()
            .map(|&i| &ATLAS.airports[i])
            .find(|a| a.code == "KBNA")
            .unwrap();
        assert!(
            airport
                .runways
                .iter()
                .any(|r| r.low == "13" && r.high == "31")
        );
        v.range = 45.;
        let base = ATLAS.background(v);
        v.layers.counties = true;
        v.layers.airports = false;
        v.layers.runways = false;
        let counties = ATLAS.background(v);
        assert!(counties.shapes.len() > base.shapes.len());
        assert!(counties.airports.is_empty());
    }

    #[test]
    fn positions_wrap_across_the_date_line() {
        let view = View {
            center: [0., 179.9],
            range: 20.,
            area: rect(0., 0., 800., 400.),
            layers: Layers::default(),
        };
        let at = view.screen([0., -179.9]);
        assert!((at.x - 520.).abs() < 0.01);
        assert!((view.pan(vec2(-120., 0.))[1] + 179.9).abs() < 0.001);
    }
}
