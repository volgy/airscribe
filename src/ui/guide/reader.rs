use super::*;

impl Guide {
    pub(super) fn article(&mut self, ui: &mut Ui, page: &Page) {
        let size = 18. + f32::from(self.zoom);
        ui.spacing_mut().item_spacing.y = 11.;
        let chapter = PAGES.iter().find(|p| p.chapter == page.chapter).unwrap();
        ui.label(
            RichText::new(format!(
                "CHAPTER {:02}    /    {}",
                page.chapter + 1,
                if page.first {
                    "OVERVIEW".into()
                } else {
                    chapter.title.to_uppercase()
                }
            ))
            .monospace()
            .size(12.)
            .color(match page.file {
                "1090es.md" => ES,
                "uat.md" => UAT,
                _ => SOFT,
            }),
        );
        ui.label(RichText::new(&page.title).size(size + 14.).color(INK));
        for (id, block) in page.blocks.iter().enumerate() {
            ui.push_id(id, |ui| match block {
                Node::Paragraph(p) => match &p.children[..] {
                    [Node::Image(image)] => self.figures.draw(ui, &image.url, page),
                    nodes => self.paragraph(ui, nodes, size, ""),
                },
                Node::Code(code) => {
                    Frame::NONE
                        .inner_margin(13)
                        .fill(BG)
                        .corner_radius(5.)
                        .show(ui, |ui| {
                            ScrollArea::horizontal()
                                .auto_shrink([false, true])
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new(&code.value)
                                            .monospace()
                                            .size(size - 4.)
                                            .color(FOCUS),
                                    );
                                });
                        });
                }
                Node::List(list) => {
                    for (i, item) in list.children.iter().enumerate() {
                        let prefix = if list.ordered {
                            format!("{}.   ", i + 1)
                        } else {
                            "•   ".into()
                        };
                        for block in item.children().unwrap() {
                            self.paragraph(ui, block.children().unwrap(), size, &prefix);
                        }
                    }
                }
                Node::Table(t) => table(ui, t, size - 2.),
                _ => {
                    ui.label(block.to_string());
                }
            });
        }
    }

    fn paragraph(&mut self, ui: &mut Ui, nodes: &[Node], size: f32, prefix: &str) {
        let mut job = text::LayoutJob::default();
        let fmt = |font_id, color| TextFormat {
            font_id,
            color,
            line_height: Some(size * 1.43),
            ..Default::default()
        };
        if !prefix.is_empty() {
            job.append(prefix, 0., fmt(FontId::proportional(size), FOCUS));
        }
        let mut links = Vec::new();
        for node in nodes {
            let format = match node {
                Node::Strong(_) => fmt(FontId::proportional(size + 1.), FOCUS),
                Node::InlineCode(_) => fmt(FontId::monospace(size - 2.), REFERENCE),
                Node::Link(link) => {
                    links.push((job.sections.len(), &link.url));
                    TextFormat {
                        underline: Stroke::new(1_f32, FOCUS),
                        ..fmt(FontId::new(size, reading_family()), FOCUS)
                    }
                }
                _ => fmt(FontId::new(size, reading_family()), INK),
            };
            job.append(&node.to_string(), 0., format);
        }
        if links.is_empty() {
            ui.label(job);
            return;
        }
        // A link may wrap across rows. Give only its glyphs a click target.
        let (pos, galley, _) = Label::new(job).selectable(false).layout_in_ui(ui);
        for (row_id, row) in galley.rows.iter().enumerate() {
            for &(section, url) in &links {
                let mut glyphs = row
                    .glyphs
                    .iter()
                    .filter(|g| g.section_index as usize == section);
                let Some(first) = glyphs.next() else { continue };
                let last = glyphs.next_back().unwrap_or(first);
                let mut area = row.rect;
                area.min.x = first.pos.x;
                area.max.x = last.pos.x + last.advance_width;
                if hit(ui, area.translate(pos.to_vec2()), (row_id, section))
                    .on_hover_text(url)
                    .clicked()
                {
                    if let Some(i) = PAGES.iter().position(|p| p.file == url) {
                        self.index = i;
                    } else {
                        let target = url.strip_prefix("../").map_or_else(
                            || url.clone(),
                            |path| format!("https://github.com/volgy/airscribe/blob/main/{path}"),
                        );
                        ui.ctx().open_url(OpenUrl::new_tab(target));
                    }
                }
            }
        }
        ui.painter().galley(pos, galley, INK);
    }
}

fn table(ui: &mut Ui, t: &markdown::mdast::Table, size: f32) {
    let columns = t.align.len();
    let widths: &[f32] = match columns {
        2 => &[0.34, 0.66],
        3 => &[0.205, 0.33, 0.465],
        4 => &[0.22, 0.23, 0.18, 0.37],
        _ => unreachable!("unsupported guide table"),
    };
    let w = ui.available_width();
    ui.spacing_mut().item_spacing.y = 0.;
    for (i, row) in t.children.iter().enumerate() {
        let font = if i == 0 {
            FontId::proportional(size)
        } else {
            FontId::new(size, reading_family())
        };
        let color = if i == 0 { FOCUS } else { INK };
        let cells: Vec<_> = row
            .children()
            .unwrap()
            .iter()
            .zip(widths)
            .map(|(cell, width)| {
                ui.painter()
                    .layout(cell.to_string(), font.clone(), color, w * width - 18.)
            })
            .collect();
        let h = cells.iter().map(|g| g.size().y).fold(0., f32::max) + 14.;
        let (_, r) = ui.allocate_space(vec2(w, h));
        if ui.is_rect_visible(r) {
            if i % 2 == 0 {
                ui.painter().rect_filled(r, 2., BG);
            }
            let mut pos = r.left_top() + vec2(9., 7.);
            for (cell, width) in cells.into_iter().zip(widths) {
                ui.painter().galley(pos, cell, color);
                pos.x += w * width;
            }
        }
    }
}
