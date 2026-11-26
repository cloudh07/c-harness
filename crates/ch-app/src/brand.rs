//! The C-Harness mark: three arcs closing on a core. `svg()` paints one color per file, so the
//! mark is drawn as one lane per tone, stacked in the same box.
//!
//! The published mark, in the repository's `assets/brand`, is drawn on a 100-unit grid in the
//! brand colors for the README and the app icon. The app draws only the design board's small
//! mark for the sidebar header: three open arcs on a 20-unit grid in the text, muted and faint
//! colors, so it sits in the shell's neutral ramp. [`lockup`] uses it.

use ch_ui::{Palette, tokens};
use gpui_kit::{Div, FontWeight, IntoElement, ParentElement, Pixels, Styled, div, px, rgb, svg};

/// The board's small mark, as the sidebar header draws it.
const SMALL: f32 = 20.0;
/// Between the small mark and the product name.
const LOCKUP_GAP: f32 = 8.0;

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

    fn lane(path: &str) -> String {
        let bytes = Assets.load(path).ok().flatten().expect(path);
        String::from_utf8(bytes.into_owned()).expect("utf-8")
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
}
