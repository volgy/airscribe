//! The repository chapters are the offline reader's only source of prose.
mod figures;
mod reader;

use super::*;
use markdown::mdast::Node;
use std::sync::LazyLock;

pub(super) fn reading_family() -> FontFamily {
    FontFamily::Name("Reading".into())
}

#[derive(Default)]
struct Page {
    file: &'static str,
    chapter: usize,
    first: bool,
    title: String,
    search: String,
    blocks: Vec<Node>,
}

fn search_text(text: &str) -> String {
    text.to_lowercase()
        .replace(['–', '‑', '−'], "-")
        .replace('’', "'")
}

static PAGES: LazyLock<Vec<Page>> = LazyLock::new(|| {
    macro_rules! chapter {
        ($file:literal) => {
            ($file, include_str!(concat!("../../../docs/", $file)))
        };
    }
    let mut pages = Vec::new();
    for (chapter, (file, source)) in [
        chapter!("aircraft.md"),
        chapter!("1090es.md"),
        chapter!("uat.md"),
        chapter!("receiver.md"),
        chapter!("teaching.md"),
    ]
    .into_iter()
    .enumerate()
    {
        let Node::Root(root) = markdown::to_mdast(source, &markdown::ParseOptions::gfm()).unwrap()
        else {
            unreachable!()
        };
        for node in root.children {
            if let Node::Heading(h) = &node {
                pages.push(Page {
                    file,
                    chapter,
                    first: h.depth == 1,
                    title: node.to_string(),
                    search: search_text(&node.to_string()),
                    ..Default::default()
                });
            } else {
                let page = pages.last_mut().unwrap();
                page.search.push(' ');
                page.search.push_str(&search_text(&node.to_string()));
                page.blocks.push(node);
            }
        }
    }
    pages
});

#[derive(Default)]
pub(super) struct Guide {
    index: usize,
    search: String,
    pub(super) zoom: i8,
    detached: bool,
    previous_view: usize,
    figures: figures::Figures,
}

impl Guide {
    pub(super) fn dock(&mut self, from: usize) {
        if from != 3 {
            self.previous_view = from;
        }
        self.detached = false;
    }

    fn contents(&mut self, ui: &mut Ui) {
        ui.label(RichText::new("FIELD GUIDE").size(22.).color(INK));
        ui.add_space(5.);
        ui.horizontal(|ui| {
            let w = ui.available_width() - 35.;
            ui.add(
                TextEdit::singleline(&mut self.search)
                    .hint_text("Search all sections")
                    .desired_width(w)
                    .font(FontId::monospace(14.)),
            );
            if ui.button("×").on_hover_text("Clear search").clicked() {
                self.search.clear();
            }
        });
        ui.add_space(9.);
        let query = search_text(self.search.trim());
        let chapter = PAGES[self.index].chapter;
        ScrollArea::vertical().id_salt("contents").show(ui, |ui| {
            let mut count = 0;
            for (i, page) in PAGES.iter().enumerate() {
                if query.is_empty() {
                    if !page.first && page.chapter != chapter {
                        continue;
                    }
                } else if !page.search.contains(&query) {
                    continue;
                }
                count += 1;
                let active = self.index == i;
                let top = page.first || !query.is_empty();
                let color = if active {
                    FOCUS
                } else if top {
                    INK
                } else {
                    SOFT
                };
                if top {
                    ui.add_space(6.);
                }
                Frame::NONE
                    .inner_margin(7)
                    .corner_radius(7.)
                    .fill(if active {
                        tint(FOCUS)
                    } else {
                        Color32::TRANSPARENT
                    })
                    .show(ui, |ui| {
                        let start = ui.cursor().min;
                        ui.set_width(ui.available_width());
                        let mut text = text::LayoutJob::default();
                        if top {
                            text.append(
                                &format!("{:02}  ", page.chapter + 1),
                                0.,
                                TextFormat::simple(FontId::monospace(13.), SOFT),
                            );
                        }
                        text.append(
                            &page.title,
                            if top { 0. } else { 15. },
                            TextFormat::simple(
                                if top {
                                    FontId::proportional(17.)
                                } else {
                                    FontId::new(15., reading_family())
                                },
                                color,
                            ),
                        );
                        let res = ui.add(Label::new(text).wrap().selectable(false));
                        let area = Rect::from_min_max(
                            start,
                            pos2(ui.max_rect().right(), res.rect.bottom()),
                        )
                        .expand(5.);
                        let link = hit(ui, area, ("section", i));
                        if active {
                            ui.painter().rect_filled(
                                rect(area.left() - 2., area.top() + 1., 3., area.height() - 2.),
                                2.,
                                FOCUS,
                            );
                        } else if link.hovered() {
                            ui.painter()
                                .rect_stroke(area, 6., (1., EDGE), StrokeKind::Inside);
                        }
                        if link.clicked() {
                            self.index = i;
                        }
                    });
            }
            if count == 0 {
                ui.colored_label(SOFT, "No matching sections");
            }
        });
    }

    fn show(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        traffic: &Traffic,
        mode: Mode,
        links: Links,
    ) -> Option<Band> {
        let side = rect(
            r.left(),
            r.top(),
            (r.width() * 0.255).clamp(220., 314.),
            r.height(),
        );
        panel(ui, side);
        let main = Rect::from_min_max(side.right_top() + vec2(12., 0.), r.max);
        let p = panel(ui, main);
        ui.scope_builder(UiBuilder::new().max_rect(side.shrink(14.)), |ui| {
            self.contents(ui)
        });
        let tools = rect(main.left() + 14., main.top() + 11., main.width() - 28., 29.);
        let x = tools.left();
        let y = tools.top();
        if button(ui, rect(x, y, 48., 29.), "Prev", false) {
            self.index = self.index.saturating_sub(1);
        }
        if button(ui, rect(x + 54., y, 48., 29.), "Next", false) {
            self.index = (self.index + 1).min(PAGES.len() - 1);
        }
        mono(
            &p,
            x + 116.,
            tools.center().y,
            format!("{:02} / {}", self.index + 1, PAGES.len()),
            13.,
            SOFT,
        );
        let end = tools.right();
        if button(
            ui,
            rect(end - 92., y, 92., 29.),
            if self.detached {
                "Dock guide"
            } else {
                "Pop out"
            },
            false,
        ) {
            self.detached = !self.detached;
        }
        for (delta, name, left) in [(-1, "A−", 184.), (1, "A+", 141.)] {
            if button(ui, rect(end - left, y, 37., 29.), name, false) {
                self.zoom = (self.zoom + delta).clamp(-2, 5);
            }
        }
        let page = &PAGES[self.index];
        let mut inspect = None;
        if let Some(band) = match page.file {
            "1090es.md" => Some(Band::Es),
            "uat.md" => Some(Band::Uat),
            _ => None,
        } {
            let source = match mode {
                Mode::Demo => "SIM",
                Mode::Live => "LIVE",
                Mode::Off => "OFF",
            };
            let area = rect((x + 188.).max(tools.center().x - 85.), y, 170., 29.);
            if example(traffic, band).is_some() {
                if button(
                    ui,
                    area,
                    &format!("Packet lab  /  {source} {}", band.link()),
                    false,
                ) {
                    inspect = Some(band);
                }
                dot(
                    &p,
                    pos2(area.left() + 12., area.center().y),
                    source_color(mode),
                );
            } else {
                let caption = if mode == Mode::Off {
                    "Receiver stopped".to_owned()
                } else if links == Links::Both || links == Links::Only(band) {
                    format!("Waiting for {}", band.link())
                } else {
                    format!("{} disabled", band.link())
                };
                p.text(
                    area.center(),
                    Align2::CENTER_CENTER,
                    caption,
                    FontId::proportional(14.),
                    SOFT,
                );
            }
        }
        let top = y + 40.;
        line(&p, pos2(main.left(), top), pos2(main.right(), top), EDGE);
        let mut body = main.shrink(6.);
        body.min.y = top + 2.;
        ui.scope_builder(UiBuilder::new().max_rect(body), |ui| {
            ui.set_clip_rect(body.intersect(ui.clip_rect()));
            ScrollArea::vertical()
                .id_salt(("article", self.index))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let inset = ((ui.available_width() - 860.) / 2.).max(17.);
                    Frame::NONE
                        .inner_margin(Margin::symmetric(inset as i8, 19))
                        .show(ui, |ui| {
                            ui.set_max_width(ui.available_width().min(860.));
                            self.article(ui, page);
                            if let Some(next) = PAGES.get(self.index + 1) {
                                ui.add_space(10.);
                                ui.separator();
                                if ui
                                    .link(
                                        RichText::new(format!("Next   /   {}", next.title))
                                            .size(18.)
                                            .color(FOCUS),
                                    )
                                    .clicked()
                                {
                                    self.index += 1;
                                }
                            }
                        });
                });
        });
        inspect
    }
}

fn example(traffic: &Traffic, band: Band) -> Option<&Packet> {
    traffic
        .current()
        .filter(|p| p.band == band)
        .or_else(|| traffic.log.iter().find(|p| p.band == band))
}

impl App {
    pub(super) fn read_guide(&mut self, ui: &mut Ui, r: Rect) {
        let detached = self.guide.detached;
        let inspect = self
            .guide
            .show(ui, r, &self.traffic, self.engine.mode, self.engine.links);
        if detached != self.guide.detached {
            self.page = if detached {
                3
            } else {
                self.guide.previous_view
            };
        }
        if let Some(band) = inspect
            && let Some(packet) = example(&self.traffic, band)
        {
            self.traffic.held = Some(packet.clone());
            self.snapshot.clear();
            self.log_scroll = 0;
            self.byte = 0;
            self.filter = if band == Band::Es { 1 } else { 2 };
            self.lesson = Default::default();
            self.page = 2;
        }
    }

    pub(super) fn guide_window(&mut self, ctx: &Context) {
        if !self.guide.detached {
            return;
        }
        ctx.show_viewport_immediate(
            ViewportId::from_hash_of("field-guide"),
            ViewportBuilder::default()
                .with_title("Airscribe  /  Field guide")
                .with_inner_size([1030., 800.])
                .with_min_inner_size([860., 540.]),
            |ctx, _| {
                if ctx.input(|i| i.viewport().close_requested()) {
                    self.guide.detached = false;
                    return;
                }
                CentralPanel::default()
                    .frame(Frame::NONE.fill(BG))
                    .show(ctx, |ui| {
                        self.read_guide(ui, ui.max_rect().shrink(10.));
                    });
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{dsp::Demod, sim::Sim};

    fn reader_context() -> Context {
        let ctx = Context::default();
        theme::apply(&ctx);
        let mut fonts = FontDefinitions::default();
        fonts.families.insert(
            reading_family(),
            fonts.families[&FontFamily::Proportional].clone(),
        );
        ctx.set_fonts(fonts);
        ctx
    }

    #[test]
    fn render_all_sections_including_the_narrow_window() {
        let ctx = reader_context();
        let mut guide = Guide::default();
        let traffic = Traffic::default();
        assert_eq!(PAGES.iter().filter(|p| p.first).count(), 5);
        for (width, height) in [(840., 520.), (1052., 606.), (1412., 796.)] {
            for (index, page) in PAGES.iter().enumerate() {
                guide.index = index;
                assert!(!page.blocks.is_empty());
                let r = rect(0., 0., width, height);
                let _ = ctx.run(
                    RawInput {
                        screen_rect: Some(r),
                        ..Default::default()
                    },
                    |ctx| {
                        CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                            assert!(
                                guide
                                    .show(ui, r, &traffic, Mode::Off, Links::Both)
                                    .is_none()
                            );
                        });
                    },
                );
            }
        }
    }

    fn click(ctx: &Context, pos: Pos2, mut draw: impl FnMut(&mut Ui, Rect)) {
        let r = rect(0., 0., 1052., 606.);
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
                    screen_rect: Some(r),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                        draw(ui, r);
                    });
                },
            );
        }
    }

    #[test]
    fn search_can_open_a_section_by_words_in_the_body() {
        let ctx = reader_context();
        let mut guide = Guide {
            search: "Reed-Solomon coding".into(),
            ..Default::default()
        };
        let pos = pos2(88., 107.);
        click(&ctx, pos, |ui, r| {
            guide.show(ui, r, &Traffic::default(), Mode::Off, Links::Both);
        });
        assert_eq!(PAGES[guide.index].title, "What error correction buys");
    }

    #[test]
    fn packet_lab_shortcut_holds_only_the_requested_link() {
        let mut app = App::new(Mode::Off, Settings::default(), None);
        let ctx = reader_context();
        app.page = 3;
        let mut samples = vec![rustfft::num_complex::Complex32::default(); 16384];
        Sim::new().fill(Band::Es, 0., &mut samples);
        Demod::new(Band::Es).push(&samples, |p| app.traffic.push(p));
        let expected = app.traffic.current().unwrap().raw.clone();
        for file in ["uat.md", "1090es.md"] {
            app.guide.index = PAGES.iter().position(|p| p.file == file).unwrap();
            click(&ctx, pos2(665., 25.), |ui, r| app.read_guide(ui, r));
            if file == "uat.md" {
                assert!(app.traffic.held.is_none());
                assert_eq!(app.page, 3);
            }
        }
        assert_eq!(app.page, 2);
        assert_eq!(app.traffic.held.unwrap().raw, expected);
    }
}
