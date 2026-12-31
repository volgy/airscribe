use super::*;

fn scroll(ui: &Ui, r: Rect, offset: &mut usize, count: usize, visible: usize) {
    if ui.rect_contains_pointer(r) {
        let delta = ui.input(|i| i.raw_scroll_delta.y);
        if delta.abs() > 0.5 {
            *offset = offset.saturating_add_signed(-delta.signum() as isize);
        }
    }
    *offset = (*offset).min(count.saturating_sub(visible));
    if count > visible {
        let h = r.height() / count as f32;
        ui.painter().rect_filled(
            rect(
                r.right() - 6.,
                r.top() + *offset as f32 * h,
                3.,
                visible as f32 * h,
            ),
            2.,
            DIM,
        );
    }
}
fn filters(ui: &Ui, r: Rect, filter: &mut usize, links: Links) {
    if let Links::Only(band) = links {
        right(
            ui.painter(),
            r.right() - 16.,
            r.top() + 21.,
            format!("{}  /  {} MHz", band.link(), band.mhz()),
            12.,
            LINKS[links.indices()[0]],
        );
        return;
    }
    for (j, &(s, accent)) in [
        ("All", None),
        (Band::Es.link(), Some(ES)),
        (Band::Uat.link(), Some(UAT)),
    ]
    .iter()
    .enumerate()
    {
        if accented_button(
            ui,
            rect(r.right() - 195. + j as f32 * 62., r.top() + 8., 57., 25.),
            s,
            *filter == j,
            accent,
        ) {
            *filter = j;
        }
    }
}
fn row(ui: &Ui, p: &Painter, r: Rect, selected: bool, n: usize, accent: Color32) -> bool {
    let res = hit(ui, r, ("row", n));
    highlight(p, r, selected, res.hovered(), accent);
    line(p, r.left_bottom(), r.right_bottom(), rgb(30, 43, 53));
    res.clicked()
}
pub(super) fn byte_cell(
    p: &Painter,
    r: Rect,
    byte: u8,
    accent: Color32,
    active: bool,
    highlighted: bool,
) {
    let (fill, fg) = if active {
        (accent, BG)
    } else if highlighted {
        (tint(accent), accent)
    } else {
        (BG, INK)
    };
    p.rect_filled(r, 6., fill);
    p.text(
        r.center(),
        Align2::CENTER_CENTER,
        format!("{byte:02X}"),
        FontId::monospace(13.),
        fg,
    );
}

impl App {
    pub fn table(&mut self, ui: &Ui, r: Rect) {
        let p = panel(ui, r);
        let x = r.left() + 15.;
        let y = r.top();
        label(&p, x, y + 20., "Aircraft", 20., INK);
        mono(
            &p,
            x + 81.,
            y + 21.,
            format!("{:02}", self.traffic.tracks.len()),
            13.,
            INK,
        );
        filters(ui, r, &mut self.filter, self.config.links);
        let labels = ["FLIGHT", "ADDRESS", "LINK", "ALT FT", "KT", "TRK", "SEEN"];
        let xs = [0., 0.19, 0.36, 0.49, 0.64, 0.75, 0.87].map(|v| x + v * (r.width() - 20.));
        for (j, name) in labels.iter().enumerate() {
            mono(&p, xs[j], y + 53., name, 11., DIM)
        }
        line(
            &p,
            pos2(x - 14., y + 66.),
            pos2(r.right() - 1., y + 66.),
            EDGE,
        );
        let body = rect(x - 13., y + 67., r.width() - 4., r.height() - 70.);
        let n = (body.height() / 26.) as usize;
        let tracks: Vec<_> = self
            .traffic
            .tracks
            .iter()
            .filter(|(k, _)| self.filter == 0 || self.filter == k.0 + 1)
            .collect();
        scroll(ui, body, &mut self.table_scroll, tracks.len(), n);
        let mut select = None;
        for (j, (&k, t)) in tracks
            .iter()
            .skip(self.table_scroll)
            .take(n)
            .copied()
            .enumerate()
        {
            let area = rect(body.left(), body.top() + j as f32 * 26., body.width(), 26.);
            if row(
                ui,
                &p,
                area,
                self.traffic.selected == Some(k),
                j,
                LINKS[k.0],
            ) {
                select = Some(k)
            }
            let d = &t.data;
            let yy = area.center().y;
            for (col, value) in [
                if d.call.is_empty() {
                    "—".into()
                } else {
                    d.call.clone()
                },
                format!("{:06X}", k.1),
                BANDS[k.0].link().to_string(),
                number(d.altitude),
                number(d.speed),
                number(d.course),
                format!("{}s", t.latest.at.elapsed().as_secs()),
            ]
            .iter()
            .enumerate()
            {
                mono(
                    &p,
                    xs[col],
                    yy,
                    value,
                    12.5,
                    match col {
                        0 | 2 => LINKS[k.0],
                        1 | 6 => SOFT,
                        _ => INK,
                    },
                );
            }
        }
        if tracks.is_empty() {
            p.text(
                body.center(),
                Align2::CENTER_CENTER,
                "No aircraft in view",
                FontId::proportional(16.),
                SOFT,
            );
        }
        if let Some(k) = select {
            if self.traffic.selected == Some(k) {
                self.traffic.selected = None
            } else {
                self.traffic.select(k)
            }
        }
    }

    pub fn hold(&mut self) {
        self.lesson = Default::default();
        if self.traffic.held.is_some() {
            self.traffic.held = None;
            self.log_scroll = 0;
            self.snapshot.clear();
        } else {
            self.traffic.held = self.traffic.current().cloned();
        }
    }
    pub fn inspector(&mut self, ui: &mut Ui, r: Rect) {
        let p = panel(ui, r);
        let x = r.left() + 14.;
        let y = r.top();
        label(&p, x, y + 20., "Frame inspector", 19., INK);
        if button(
            ui,
            rect(r.right() - 76., y + 8., 63., 25.),
            if self.traffic.held.is_some() {
                "Resume"
            } else {
                "Hold"
            },
            self.traffic.held.is_some(),
        ) {
            self.hold()
        }
        if button(
            ui,
            rect(r.right() - 158., y + 8., 76., 25.),
            "Expand",
            false,
        ) {
            self.snapshot.clear();
            if self.traffic.held.is_none() {
                self.hold()
            }
            self.page = 2
        }
        let Some(a) = self.traffic.current() else {
            p.text(
                r.center(),
                Align2::CENTER_CENTER,
                "Waiting for a verified frame",
                FontId::proportional(17.),
                SOFT,
            );
            return;
        };
        let i = usize::from(a.band == Band::Uat);
        let c = LINKS[i];
        mono(&p, x + 141., y + 21., a.band.link(), 12., c);
        let id = a
            .report
            .id
            .map(|v| format!("{v:06X}"))
            .unwrap_or_else(|| "GROUND".to_owned());
        let status = if i == 0 {
            "CRC OK".to_owned()
        } else {
            format!("RS +{}", a.fixes)
        };
        mono(&p, x, y + 51., format!("{id}   {}", a.report.label), 12., c);
        right(&p, r.right() - 14., y + 51., status, 11., INK);
        let bytes = &a.raw;
        self.byte = self.byte.min(13);
        let scope_h = (r.height() - 137.).clamp(54., 125.);
        let scope = rect(x, y + 70., r.width() - 28., scope_h);
        let start = 0;
        let available = (a.raw.len() - start).min(14);
        let mut select = None;
        let (offset, mult) = if i == 0 { (16, 16) } else { (36, 8) };
        let a0 = if start == 0 { 0 } else { offset + mult * start };
        let a1 = offset + mult * (start + available);
        let samples = &a.scope[a0..a1];
        let scale = if i == 0 {
            samples.iter().copied().fold(0.01, f32::max)
        } else {
            1.8
        };
        let xx = |j: usize| scope.left() + j as f32 * scope.width() / samples.len() as f32;
        p.rect_filled(scope, 3., BG);
        for j in 1..4 {
            let y = scope.top() + scope_h * j as f32 / 4.;
            line(
                &p,
                pos2(scope.left(), y),
                pos2(scope.right(), y),
                rgb(28, 43, 52),
            );
        }
        if start == 0 {
            p.rect_filled(
                rect(
                    scope.left(),
                    scope.top(),
                    xx(offset) - scope.left(),
                    scope.height(),
                ),
                1.,
                CONTROL,
            );
        }
        for j in start..start + available {
            let k = offset + mult * j - a0;
            let cell = rect(xx(k), scope.top(), xx(k + mult) - xx(k), scope.height());
            if j == self.byte {
                p.rect_filled(cell, 1., tint(c));
                line(&p, cell.left_bottom(), cell.right_bottom(), c);
            }
            line(&p, cell.left_top(), cell.left_bottom(), EDGE);
        }
        let sy = scope_h - 9.;
        let path = samples
            .iter()
            .enumerate()
            .map(|(j, &v)| {
                let h = if i == 0 {
                    v / scale
                } else {
                    (0.5 + 0.5 * v / scale).clamp(0., 1.)
                };
                pos2(xx(j), scope.top() + 4. + (1. - h) * sy)
            })
            .collect();
        p.add(Shape::line(path, Stroke::new(1.8_f32, c)));
        let yy = scope.bottom() + 17.;
        let visible = 14;
        let dx = scope.width() / visible as f32;
        for (j, b) in bytes.iter().skip(start).take(visible).enumerate() {
            let cell = rect(x + j as f32 * dx, yy - 10., dx - 2., 21.);
            let res = hit(ui, cell, ("byte", j));
            if res.clicked() {
                select = Some(j + start)
            }
            byte_cell(&p, cell, *b, c, j + start == self.byte, res.hovered());
        }
        let row_y = yy + 28.;
        mono(
            &p,
            x,
            row_y,
            format!("B{:02}  {:08b}", self.byte, bytes[self.byte]),
            12.,
            c,
        );
        right(
            &p,
            r.right() - 14.,
            row_y,
            format!(
                "{} B    {:.1} dBFS    {}.{:03}",
                bytes.len(),
                a.level,
                clock(a.utc),
                a.utc % 1000
            ),
            11.,
            SOFT,
        );
        if let Some(j) = select {
            self.byte = j;
            self.traffic.held = Some(a.clone());
            self.lesson = Default::default()
        }
    }
    pub fn lab(&mut self, ui: &mut Ui, r: Rect) {
        let w = (r.width() * 0.37).round();
        let list = rect(r.left(), r.top(), w, r.height());
        let p = panel(ui, list);
        let x = r.left() + 15.;
        let y = r.top();
        label(&p, x, y + 20., "Verified packets", 20., INK);
        filters(ui, list, &mut self.filter, self.config.links);
        let body = rect(
            list.left() + 2.,
            y + 49.,
            list.width() - 4.,
            list.height() - 55.,
        );
        let n = (body.height() / 46.) as usize;
        // Keep the row under the pointer stationary, even on a very busy channel.
        if ui.rect_contains_pointer(body) || self.traffic.held.is_some() {
            if self.snapshot.is_empty() {
                self.snapshot.extend(self.traffic.log.iter().cloned());
            }
        } else {
            self.snapshot.clear();
            self.log_scroll = 0;
        }
        let source: Box<dyn Iterator<Item = &Packet>> = if self.snapshot.is_empty() {
            Box::new(self.traffic.log.iter())
        } else {
            Box::new(self.snapshot.iter())
        };
        let packets: Vec<_> = source
            .filter(|a| self.filter == 0 || a.band == BANDS[self.filter - 1])
            .collect();
        scroll(ui, body, &mut self.log_scroll, packets.len(), n);
        for (j, &a) in packets.iter().skip(self.log_scroll).take(n).enumerate() {
            let area = rect(body.left(), body.top() + 46. * j as f32, body.width(), 46.);
            let i = usize::from(a.band == Band::Uat);
            if row(
                ui,
                &p,
                area,
                self.traffic.held.as_ref().is_some_and(|v| v.at == a.at),
                j,
                LINKS[i],
            ) {
                self.traffic.held = Some(a.clone());
                self.byte = 0;
                self.lesson = Default::default();
            }
            let y = area.top() + 13.;
            mono(
                &p,
                x,
                y,
                format!("{}.{:03}", clock(a.utc), a.utc % 1000),
                12.,
                SOFT,
            );
            mono(&p, x + 109., y, a.band.link(), 12., LINKS[i]);
            mono(
                &p,
                x + 198.,
                y,
                a.report
                    .id
                    .map(|v| format!("{v:06X}"))
                    .unwrap_or_else(|| "GROUND".into()),
                12.,
                INK,
            );
            right(
                &p,
                area.right() - 17.,
                y,
                format!("{:.1} dBFS", a.level),
                12.,
                SOFT,
            );
            label(
                &p,
                x,
                y + 18.,
                format!("{}   {}", a.report.label, a.report.call),
                14.,
                INK,
            );
        }
        self.teach(
            ui,
            rect(list.right() + 12., y, r.width() - w - 12., r.height()),
        );
    }
}
