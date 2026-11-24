//! The board's small parts that carry a level in cells: a chip, the risk chip, the status chip,
//! the context meter and a row of cells with words beside it. Chips are neutral; the cells carry
//! the level and the words name it.

use std::sync::Arc;

use ch_core::SessionState;
use ch_ui::Palette;
use ch_ui::cell_row::{self, Risk, Row};
use ch_ui::tokens;
use gpui_kit::{
    AnyElement, Div, ElementId, FontFeatures, FontWeight, IntoElement, ParentElement, SharedString,
    Styled, div, px, rgb,
};

use crate::cells::{cells, mark};
use crate::ring::{ring, still};
use crate::view_model::{StatusMark, status_color, status_mark, status_word};

/// The space between the meter's cells and its words.
const METER_GAP: f32 = 8.0;

/// Digits of equal width, so a number that changes does not shift the words after it.
fn tabular() -> FontFeatures {
    FontFeatures(Arc::new(vec![("tnum".into(), 1)]))
}

/// A label that cannot be pressed, so it has no hover or pressed look, with `lead` before it.
pub fn chip(p: Palette, lead: Option<AnyElement>, label: impl Into<SharedString>) -> Div {
    let style = tokens::text::LABEL_TINY;
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(tokens::space::ICON_GAP))
        .h(px(tokens::height::CHIP))
        .px(px(tokens::chip::PAD_X))
        .rounded(px(tokens::radius::SMALL))
        .border_1()
        .border_color(rgb(p.border))
        .text_size(px(style.size))
        .line_height(px(style.line))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(p.text_muted))
        .whitespace_nowrap()
        .children(lead)
        .child(label.into())
}

/// A chip that names how risky an action is, with one, two or three cells lit before the words.
pub fn risk_chip(id: impl Into<ElementId>, p: Palette, risk: Risk) -> Div {
    // Risk cells never blink, so whether motion is reduced makes no difference here.
    let level = cells(id, &p, &risk.row(), false);
    chip(p, Some(level), risk.label())
}

/// A session's state as a chip: its mark and one word. A label, so it has no hover state. The
/// Working cells and the ring move unless `reduce_motion` is set.
pub fn status_chip(
    id: impl Into<ElementId>,
    p: Palette,
    state: SessionState,
    reduce_motion: bool,
) -> Div {
    let lead = match status_mark(state) {
        StatusMark::Cells(cell_state) => mark(
            id,
            &p,
            cell_state,
            ch_ui::cells::ROW,
            ch_ui::cells::ROW.side(),
            reduce_motion,
        ),
        StatusMark::Ring if reduce_motion => {
            still(ch_ui::ring::SM, p.text_muted).into_any_element()
        }
        StatusMark::Ring => ring(id, ch_ui::ring::SM, p.text_muted).into_any_element(),
    };
    chip(p, Some(lead), status_word(state)).text_color(rgb(status_color(p, state)))
}

/// The share of the context in use as ten cells and words, then `more` after a middle dot, such
/// as the run's cost. From 80% the cells turn amber and the words say it is nearly full.
pub fn meter(id: impl Into<ElementId>, p: Palette, percent: u8, more: Option<&str>) -> Div {
    // The meter's cells never blink, so whether motion is reduced makes no difference here.
    cell_line(
        id,
        p,
        &cell_row::meter(percent),
        meter_line(percent, more),
        false,
    )
}

/// A row of cells and the small muted words that say what it counts, as the meter and a trace's
/// strip stand beside text.
pub fn cell_line(
    id: impl Into<ElementId>,
    p: Palette,
    row: &Row,
    words: impl Into<SharedString>,
    reduce_motion: bool,
) -> Div {
    let style = tokens::text::META;
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(METER_GAP))
        .text_size(px(style.size))
        .line_height(px(style.line))
        .text_color(rgb(p.text_muted))
        .whitespace_nowrap()
        .child(cells(id, &p, row, reduce_motion))
        .child(div().font_features(tabular()).child(words.into()))
}

/// The meter's words with `more` after a middle dot.
fn meter_line(percent: u8, more: Option<&str>) -> String {
    let words = cell_row::meter_words(percent);
    match more {
        Some(more) => format!("{words} · {more}"),
        None => words,
    }
}

#[cfg(test)]
mod tests {
    use super::meter_line;

    #[test]
    fn the_meter_says_the_share_then_anything_more_after_a_dot() {
        assert_eq!(meter_line(38, None), "38% context");
        assert_eq!(meter_line(38, Some("$0.42")), "38% context · $0.42");
        assert_eq!(
            meter_line(86, Some("$1.20")),
            "86% context, nearly full · $1.20"
        );
    }
}
