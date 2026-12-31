use super::*;
use std::sync::mpsc;

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(super) struct Hit {
    pub name: String,
    pub point: Point,
    pub airport: bool,
}

type Matches = Result<Vec<Hit>, String>;

fn decode(json: &str) -> Matches {
    let payload: serde_json::Value =
        serde_json::from_str(json).map_err(|_| "Invalid search response")?;
    let features = payload["features"]
        .as_array()
        .ok_or("Invalid search response")?;
    let mut hits = vec![];
    for feature in features.iter().take(8) {
        let xy = &feature["geometry"]["coordinates"];
        let (Some(lon), Some(lat)) = (xy[0].as_f64(), xy[1].as_f64()) else {
            continue;
        };
        if lat.abs() > 90. || lon.abs() > 180. {
            continue;
        }
        let prop = &feature["properties"];
        let text = |key: &str| prop[key].as_str().unwrap_or("").trim();
        let street = format!("{} {}", text("housenumber"), text("street"));
        let mut parts = vec![];
        for s in [
            text("name"),
            street.trim(),
            text("city"),
            text("state"),
            text("postcode"),
            text("country"),
        ] {
            if !s.is_empty() && !parts.contains(&s) {
                parts.push(s);
            }
        }
        if !parts.is_empty() {
            hits.push(Hit {
                name: parts.join(", "),
                point: [lat, lon],
                airport: text("osm_value") == "aerodrome",
            });
        }
    }
    Ok(hits)
}

fn lookup(query: &str) -> Matches {
    let config = ureq::Agent::config_builder()
        .https_only(true)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(8)))
        .user_agent(concat!(
            "Airscribe/",
            env!("CARGO_PKG_VERSION"),
            " (https://github.com/volgy/airscribe)"
        ))
        .build();
    let agent: ureq::Agent = config.into();
    let url = std::env::var("AIRSCRIBE_PHOTON_URL")
        .unwrap_or_else(|_| "https://photon.komoot.io/api/".into());
    let mut response = agent
        .get(url.as_str())
        .query("q", query)
        .query("limit", "6")
        .query("lang", "en")
        .call()
        .map_err(|_| "Online search unavailable. Check your connection or use offline results.")?;
    let json = response
        .body_mut()
        .with_config()
        .limit(256 * 1024)
        .read_to_string()
        .map_err(|_| "Could not read address results.")?;
    decode(&json)
}

#[derive(Default)]
pub(super) struct Search {
    pending: Option<(String, mpsc::Receiver<Matches>)>,
    cached: Option<(String, Matches)>,
    local: Vec<Hit>,
    last_query: String,
}

impl Search {
    fn poll(&mut self) {
        if let Some((q, rx)) = &self.pending {
            let result = match rx.try_recv() {
                Ok(hits) => hits,
                Err(mpsc::TryRecvError::Empty) => return,
                Err(mpsc::TryRecvError::Disconnected) => Err("Search interrupted".into()),
            };
            self.cached = Some((q.clone(), result));
            self.pending = None;
        }
    }

    pub fn show(&mut self, ui: &mut Ui, query: &mut String, focus: bool) -> Option<Hit> {
        self.poll();
        let mut chosen = None;
        ui.spacing_mut().item_spacing = vec2(8., 8.);
        ui.horizontal(|ui| {
            let input = ui.add(
                TextEdit::singleline(query)
                    .desired_width(338.)
                    .margin(Margin::symmetric(10, 9))
                    .char_limit(240)
                    .hint_text("City, airport code or partial street address"),
            );
            if focus {
                input.request_focus();
                if let Some(mut state) = TextEdit::load_state(ui.ctx(), input.id) {
                    state.cursor.set_char_range(Some(text::CCursorRange::two(
                        text::CCursor::new(0),
                        text::CCursor::new(query.chars().count()),
                    )));
                    state.store(ui.ctx(), input.id);
                }
            }
            let q = query.trim();
            if self.last_query != q {
                self.local = ATLAS.search(q);
                self.last_query = q.to_owned();
            }
            let waiting = self.pending.is_some();
            let cached = matches!(&self.cached,Some((key,Ok(_))) if key==q);
            if ui
                .add_enabled(
                    !waiting && !cached && q.chars().count() >= 3,
                    Button::new(if waiting {
                        "Searching…"
                    } else {
                        "Search online"
                    })
                    .min_size(vec2(133., 40.)),
                )
                .clicked()
            {
                let (tx, rx) = mpsc::channel();
                self.pending = Some((q.to_owned(), rx));
                let q = q.to_owned();
                std::thread::spawn(move || {
                    let _ = tx.send(lookup(&q));
                });
            }
        });
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Online search sends your text to Photon.")
                    .size(15.)
                    .color(SOFT),
            );
            ui.hyperlink_to(
                RichText::new("© OpenStreetMap contributors").size(15.),
                "https://www.openstreetmap.org/copyright",
            );
        });
        let q = query.trim();
        let online = self.cached.as_ref().filter(|(key, _)| key == q);
        ScrollArea::vertical()
            .id_salt(("places", q, online.is_some()))
            .max_height(202.)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 3.;
                if let Some((_, result)) = online {
                    match result {
                        Err(e) => {
                            ui.colored_label(CAUTION, e);
                        }
                        Ok(hits) if hits.is_empty() => {
                            ui.colored_label(
                                SOFT,
                                "No online matches. Try adding a city or region.",
                            );
                        }
                        _ => {}
                    }
                }
                let results = online
                    .and_then(|(_, r)| r.as_ref().ok())
                    .into_iter()
                    .flatten()
                    .map(|h| (h, "ONLINE"))
                    .chain(self.local.iter().map(|h| (h, "OFFLINE")));
                for (hit, source) in results {
                    let [lat, lon] = hit.point;
                    let (area, response) = ui
                        .allocate_exact_size(vec2(ui.available_width() - 10., 38.), Sense::click());
                    let p = ui.painter();
                    p.rect_filled(
                        area,
                        7.,
                        if response.hovered() || response.has_focus() {
                            HOVER
                        } else {
                            CONTROL
                        },
                    );
                    let mut job = text::LayoutJob::simple_singleline(
                        hit.name.clone(),
                        FontId::proportional(17.),
                        INK,
                    );
                    job.wrap = text::TextWrapping::truncate_at_width(area.width() - 96.);
                    let galley = p.layout_job(job);
                    p.galley(
                        pos2(area.left() + 10., area.center().y - galley.size().y / 2.),
                        galley,
                        INK,
                    );
                    right(p, area.right() - 10., area.center().y, source, 12., SOFT);
                    if response
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .on_hover_text(format!("{}\n{lat:.5}°, {lon:.5}°", hit.name))
                        .clicked()
                    {
                        chosen = Some(hit.clone());
                    }
                }
                if self.local.is_empty() && online.is_none() {
                    ui.add_space(24.);
                    ui.vertical_centered(|ui| {
                        if q.chars().count() < 2 {
                            ui.label(
                                RichText::new("Search cities and airports offline")
                                    .size(20.)
                                    .color(INK),
                            );
                            ui.colored_label(SOFT, "Try Nashville, KBNA or BNA.");
                        } else {
                            ui.label(RichText::new("No offline matches").size(20.).color(INK));
                        }
                        ui.add_space(10.);
                        ui.colored_label(
                            SOFT,
                            "For a street address, include the city and click Search online.",
                        );
                    });
                }
            });
        chosen
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn address_results_use_longitude_first_and_skip_invalid_points() {
        let sample = r#"{"features":[{"geometry":{"coordinates":[-86.68,36.12]},"properties":{"street":"Terminal Dr","city":"Nashville"}},{"geometry":{"coordinates":[-20,200]}}]}"#;
        let hits = decode(sample).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].point, [36.12, -86.68]);
        assert_eq!(hits[0].name, "Terminal Dr, Nashville");
        assert!(decode("{}").is_err());
    }

    #[test]
    #[ignore = "explicit public test query to Photon"]
    fn photon_public_landmark() {
        assert!(
            lookup("Nashville International Airport")
                .unwrap()
                .iter()
                .any(|h| (h.point[0] - 36.12).abs() < 0.04 && (h.point[1] + 86.68).abs() < 0.04)
        );
    }
}
