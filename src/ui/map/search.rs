use super::*;
use std::sync::mpsc;

#[derive(Clone, Debug, PartialEq)]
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

    pub fn show(&mut self, ui: &mut Ui, query: &mut String, selected: &mut Option<Hit>) -> bool {
        self.poll();
        let mut chosen = false;
        ui.horizontal(|ui| {
            let input = ui.add(
                TextEdit::singleline(query)
                    .desired_width(445.)
                    .char_limit(240)
                    .hint_text("City, airport code or partial street address"),
            );
            if input.changed() {
                *selected = None;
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
                    }),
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
            ui.colored_label(SOFT, "Search online sends this text to Photon.");
            ui.hyperlink_to(
                "© OpenStreetMap contributors",
                "https://www.openstreetmap.org/copyright",
            );
        });
        let q = query.trim();
        let online = self.cached.as_ref().filter(|(key, _)| key == q);
        ScrollArea::vertical()
            .id_salt(("places", q))
            .max_height(124.)
            .min_scrolled_height(124.)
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
                    .map(|h| (h, "Online"))
                    .chain(self.local.iter().map(|h| (h, "Offline")));
                for (hit, source) in results {
                    let [lat, lon] = hit.point;
                    let response = ui.add(
                        Button::new(&hit.name)
                            .selected(selected.as_ref() == Some(hit))
                            .truncate()
                            .min_size(vec2(ui.available_width(), 23.)),
                    );
                    if response
                        .on_hover_text(format!("{source}   {lat:.5}°, {lon:.5}°\n{}", hit.name))
                        .clicked()
                    {
                        *selected = Some(hit.clone());
                        chosen = true;
                    }
                }
                if self.local.is_empty() && online.is_none() {
                    ui.colored_label(
                        SOFT,
                        if q.len() < 2 {
                            "Search offline by city or airport. Try KBNA, BNA or Nashville."
                        } else {
                            "No offline matches. Use Search online for a street or address."
                        },
                    );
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
