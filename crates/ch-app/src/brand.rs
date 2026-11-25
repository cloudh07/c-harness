//! The C-Harness mark: three arcs closing on a core. `svg()` paints one color per file, so the
//! mark is drawn as one lane per tone, stacked in the same box.
//!
//! Two drawings exist. The published mark, in the repository's `assets/brand`, is drawn on a
//! 100-unit grid in the brand colors and is what [`mark`] shows. The design board draws its own
//! small mark for the sidebar header: three open arcs on a 20-unit grid in the text, muted and
//! faint colors, so it sits in the shell's neutral ramp. [`lockup`] uses that one.

use ch_ui::{Palette, tokens};
use gpui_kit::{Div, FontWeight, IntoElement, ParentElement, Pixels, Styled, div, px, rgb, svg};

/// At or below this size the three arcs blur together, so the two-arc compact mark is drawn.
const COMPACT_MAX: f32 = 32.0;
/// The board's small mark, as the sidebar header draws it.
const SMALL: f32 = 20.0;
/// Between the small mark and the product name.
const LOCKUP_GAP: f32 = 8.0;

fn lanes(p: Palette, size: Pixels) -> Vec<(&'static str, u32)> {
    if size <= px(COMPACT_MAX) {
        vec![
            ("brand/compact-outer.svg", p.mark.outer),
            ("brand/compact-inner.svg", p.mark.middle),
            ("brand/compact-core.svg", p.mark.core),
        ]
    } else {
        vec![
            ("brand/outer.svg", p.mark.outer),
            ("brand/middle.svg", p.mark.middle),
            ("brand/inner.svg", p.mark.inner),
            ("brand/core.svg", p.mark.core),
        ]
    }
}

/// The board's small mark, lane by lane: the outer arc and the core in the text color, the
/// middle arc muted and the inner arc faint.
fn small_lanes(p: Palette) -> [(&'static str, u32); 4] {
    [
        ("brand/small-outer.svg", p.text),
        ("brand/small-middle.svg", p.text_muted),
        ("brand/small-inner.svg", p.text_faint),
        ("brand/small-core.svg", p.text),
    ]
}

/// Lanes stacked in one box `size` px square.
fn stack(size: Pixels, lanes: impl IntoIterator<Item = (&'static str, u32)>) -> Div {
    div()
        .relative()
        .flex_none()
        .size(size)
        .children(lanes.into_iter().map(move |(path, color)| {
            svg()
                .path(path)
                .absolute()
                .top_0()
                .left_0()
                .size(size)
                .text_color(rgb(color))
        }))
}

/// The published mark at `size`.
pub fn mark(p: Palette, size: Pixels) -> Div {
    stack(size, lanes(p, size))
}

/// The board's small mark next to the product name, for the sidebar header.
pub fn lockup(p: Palette) -> impl IntoElement {
    let ui = tokens::text::UI;
    div()
        .flex()
        .items_center()
        .gap(px(LOCKUP_GAP))
        .child(stack(px(SMALL), small_lanes(p)))
        .child(
            div()
                .text_size(px(ui.size))
                .line_height(px(ui.line))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(p.text))
                .child("C-Harness"),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::Assets;
    use gpui_kit::AssetSource;

    /// The part of a lane file that says where it draws: a path's `d` or a circle's radius.
    fn geometry(svg: &str) -> String {
        let key = if svg.contains("<path") {
            "d=\""
        } else {
            "r=\""
        };
        let start = svg.find(key).expect("lane has geometry") + key.len();
        let end = start + svg[start..].find('"').expect("closed attribute");
        format!("{key}{}\"", &svg[start..end])
    }

    fn lane(path: &str) -> String {
        let bytes = Assets.load(path).ok().flatten().expect(path);
        String::from_utf8(bytes.into_owned()).expect("utf-8")
    }

    #[test]
    fn lanes_redraw_the_published_marks() {
        let full = include_str!("../../../assets/brand/mark-on-dark.svg");
        let compact = include_str!("../../../assets/brand/mark-compact.svg");
        for (size, whole) in [(px(64.0), full), (px(16.0), compact)] {
            for (path, _) in lanes(ch_ui::DARK, size) {
                let shape = geometry(&lane(path));
                assert!(
                    whole.contains(&shape),
                    "{path}: {shape} is not in the published mark"
                );
            }
        }
    }

    #[test]
    fn the_small_mark_is_the_boards_drawing_in_the_neutral_ramp() {
        let p = ch_ui::DARK;
        let lanes = small_lanes(p);
        for (path, _) in lanes {
            let svg = lane(path);
            assert!(svg.contains(r#"viewBox="0 0 20 20""#), "{path}");
        }
        for (path, _) in &lanes[..3] {
            assert!(lane(path).contains(r#"stroke-width="1.6""#), "{path}");
        }
        assert_eq!(
            lanes.map(|(_, color)| color),
            [p.text, p.text_muted, p.text_faint, p.text]
        );
    }

    #[test]
    fn small_sizes_use_the_compact_mark() {
        assert_eq!(lanes(ch_ui::DARK, px(16.0)).len(), 3);
        assert_eq!(lanes(ch_ui::DARK, px(32.0)).len(), 3);
        assert_eq!(lanes(ch_ui::DARK, px(48.0)).len(), 4);
    }
}
