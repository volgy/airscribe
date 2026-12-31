//! Color communicates a role. The logo keeps its original mint in either source mode.
use super::*;

pub(super) const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

pub(super) const BG: Color32 = rgb(9, 14, 19);
pub(super) const PANEL: Color32 = rgb(16, 24, 31);
pub(super) const EDGE: Color32 = rgb(42, 58, 68);
pub(super) const INK: Color32 = rgb(225, 235, 239);
pub(super) const SOFT: Color32 = rgb(158, 178, 190);
pub(super) const DIM: Color32 = rgb(125, 148, 161);
pub(super) const BRAND: Color32 = rgb(85, 238, 188);
pub(super) const ES: Color32 = BRAND;
pub(super) const UAT: Color32 = rgb(87, 188, 255);
pub(super) const LINKS: [Color32; 2] = [ES, UAT];
pub(super) const CAUTION: Color32 = rgb(255, 153, 78);
pub(super) const FAULT: Color32 = rgb(255, 139, 127);
pub(super) const TRACE_I: Color32 = rgb(255, 232, 105);
pub(super) const TRACE_Q: Color32 = rgb(255, 128, 178);
pub(super) const REFERENCE: Color32 = rgb(184, 197, 207);
pub(super) const MAP_ACCENT: Color32 = rgb(246, 207, 148);

pub(super) fn source_color(mode: Mode) -> Color32 {
    match mode {
        Mode::Live => rgb(249, 190, 93),
        Mode::Demo => rgb(208, 235, 117),
        Mode::Off => SOFT,
    }
}

// General controls stay neutral. Link filters and inspected data inherit the link hue.
pub(super) const CONTROL: Color32 = rgb(32, 45, 56);
pub(super) const HOVER: Color32 = rgb(45, 60, 73);
pub(super) const SELECTED: Color32 = rgb(68, 87, 103);
pub(super) const FOCUS: Color32 = Color32::WHITE;
pub(super) const BUTTON_RADIUS: u8 = 12;

pub(super) fn apply(ctx: &Context) {
    ctx.set_theme(Theme::Dark);
    let mut v = Visuals::dark();
    v.window_fill = PANEL;
    v.panel_fill = BG;
    v.extreme_bg_color = BG;
    v.faint_bg_color = CONTROL;
    v.hyperlink_color = INK;
    v.warn_fg_color = CAUTION;
    v.error_fg_color = FAULT;
    v.selection.bg_fill = SELECTED;
    v.selection.stroke = Stroke::new(1.5_f32, FOCUS);
    v.widgets.noninteractive.fg_stroke.color = INK;
    v.widgets.noninteractive.bg_stroke.color = EDGE;
    for (widget, fill, fg) in [
        (&mut v.widgets.inactive, CONTROL, INK),
        (&mut v.widgets.hovered, HOVER, FOCUS),
        (&mut v.widgets.active, SELECTED, FOCUS),
        (&mut v.widgets.open, SELECTED, FOCUS),
    ] {
        widget.corner_radius = CornerRadius::same(BUTTON_RADIUS);
        widget.bg_fill = fill;
        widget.weak_bg_fill = fill;
        widget.bg_stroke = Stroke::NONE;
        widget.fg_stroke.color = fg;
        widget.expansion = 0.;
    }
    ctx.set_visuals(v);
    ctx.style_mut(|style| {
        style.spacing.button_padding = vec2(9., 4.);
        style.spacing.interact_size.y = 24.;
        style.visuals.interact_cursor = Some(CursorIcon::PointingHand);
    });
}

pub(super) fn tint(accent: Color32) -> Color32 {
    PANEL.lerp_to_gamma(accent, 0.16)
}

pub(super) fn highlight(p: &Painter, r: Rect, selected: bool, hovered: bool, accent: Color32) {
    if selected || hovered {
        p.rect_filled(r, 5., if selected { tint(accent) } else { CONTROL });
        if selected {
            p.rect_filled(
                rect(r.left(), r.top() + 3., 3., r.height() - 6.),
                2.,
                accent,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(color: Color32) -> f32 {
        let linear = Rgba::from(color);
        0.2126 * linear.r() + 0.7152 * linear.g() + 0.0722 * linear.b()
    }

    #[test]
    fn distinguish_sources_links_traces_and_selection() {
        let roles = [
            ES,
            UAT,
            TRACE_I,
            TRACE_Q,
            source_color(Mode::Live),
            source_color(Mode::Demo),
            FOCUS,
            CAUTION,
            FAULT,
        ];
        for (i, color) in roles.iter().enumerate() {
            assert!(!roles[..i].contains(color));
        }
    }

    #[test]
    fn primary_text_contrasts_with_its_surface() {
        let check = |fg, bg| {
            let contrast = (luminance(fg) + 0.05) / (luminance(bg) + 0.05);
            assert!(
                contrast >= 4.5,
                "{fg:?} over {bg:?} has contrast {contrast:.2}"
            );
        };
        for fg in [
            DIM,
            SOFT,
            INK,
            ES,
            UAT,
            TRACE_I,
            TRACE_Q,
            CAUTION,
            FAULT,
            source_color(Mode::Live),
            source_color(Mode::Demo),
        ] {
            check(fg, PANEL);
        }
        for accent in LINKS {
            check(accent, BG);
            check(accent, HOVER);
            for fg in [TRACE_I, TRACE_Q, INK, SOFT] {
                check(fg, tint(accent));
            }
        }
        for mode in [Mode::Live, Mode::Demo] {
            check(source_color(mode), CONTROL);
            check(source_color(mode), HOVER);
        }
        check(INK, SELECTED);
        check(FOCUS, SELECTED);
    }
}
