//! The board's small parts: a chip, the risk chip, the status chip, the context meter, a row of
//! cells with words beside it, a key cap, the chip for what waits for the core, a legend's role
//! square and the skeleton. Chips are neutral; the cells carry the level and the words name it.

use std::sync::Arc;

use ch_core::SessionState;
use ch_ui::Palette;
use ch_ui::cell_row::{self, Risk, Row};
use ch_ui::tokens;
use gpui_kit::{
    AnyElement, Div, ElementId, FontFeatures, FontWeight, ParentElement, SharedString, Styled, div,
    px, rgb,
};

use crate::cells::{cells, mark};
use crate::ring::turning;
use crate::view_model::{StatusMark, status_color, status_mark, status_word};

/// The space between the meter's cells and its words.
const METER_GAP: f32 = 8.0;
/// A key cap's padding either side of its words.
const KEY_PAD_X: f32 = 5.0;
/// The square that names a role in a legend.
const ROLE_DOT: f32 = 8.0;
const ROLE_DOT_RADIUS: f32 = 1.0;
/// The skeleton's rows: a square where the mark will be and a bar where the title will be, three
/// bars of different lengths so the list does not read as a pattern.
const SKELETON_BARS: [f32; 3] = [150.0, 110.0, 170.0];
const SKELETON_MARK: f32 = 11.0;
const SKELETON_MARK_RADIUS: f32 = 2.0;
const SKELETON_BAR: f32 = 8.0;
const SKELETON_MARK_GAP: f32 = 8.0;
const SKELETON_ROW_GAP: f32 = 14.0;
const SKELETON_PAD_Y: f32 = 10.0;

/// Digits of equal width, so a number that changes does not shift the words after it.
pub(crate) fn tabular() -> FontFeatures {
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
/// ring of a state at work turns unless `reduce_motion` is set.
pub fn status_chip(
    id: impl Into<ElementId>,
    p: Palette,
    state: SessionState,
    reduce_motion: bool,
) -> Div {
    let lead = status_lead(id, p, state, reduce_motion);
    chip(p, Some(lead), status_word(state)).text_color(rgb(status_color(p, state)))
}

/// The mark that leads a session state's word: its pattern in the nine cells, or the ring while
/// work is in flight. The ring holds still when motion is reduced.
pub fn status_lead(
    id: impl Into<ElementId>,
    p: Palette,
    state: SessionState,
    reduce_motion: bool,
) -> AnyElement {
    lead(id, p, status_mark(state), reduce_motion)
}

/// `mark_shown` as it leads a word: nine cells in the row size, or the 12 px muted ring. The
/// ring holds still when motion is reduced.
pub fn lead(
    id: impl Into<ElementId>,
    p: Palette,
    mark_shown: StatusMark,
    reduce_motion: bool,
) -> AnyElement {
    match mark_shown {
        StatusMark::Cells(cell_state) => mark(
            id,
            &p,
            cell_state,
            ch_ui::cells::ROW,
            ch_ui::cells::ROW.side(),
            reduce_motion,
        ),
        StatusMark::Ring => turning(id, ch_ui::ring::SM, p.text_muted, reduce_motion),
    }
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

/// A key cap in the interface font, as a shortcut is written: `Ctrl K`, `Enter`, `Esc`.
pub fn kbd(p: Palette, keys: impl Into<SharedString>) -> Div {
    let style = tokens::text::LABEL_TINY;
    div()
        .flex()
        .flex_none()
        .items_center()
        .h(px(tokens::height::KEY))
        .px(px(KEY_PAD_X))
        .rounded(px(tokens::radius::KEY))
        .border_1()
        .border_color(rgb(p.border_strong))
        .bg(rgb(p.elevated))
        .text_size(px(style.size))
        .line_height(px(style.line))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(p.text_muted))
        .whitespace_nowrap()
        .child(keys.into())
}

/// A chip that marks something the session model cannot report yet: a dashed edge and faint
/// words, so it never reads as a state.
pub fn core_chip(p: Palette) -> Div {
    chip(p, None, "waits for the core")
        .border_dashed()
        .text_color(rgb(p.text_faint))
}

/// A small square of `color` that names a role in a legend.
pub fn role_dot(color: u32) -> Div {
    div()
        .flex_none()
        .size(px(ROLE_DOT))
        .rounded(px(ROLE_DOT_RADIUS))
        .bg(rgb(color))
}

/// Grey rows where a list will be, for a list whose shape is known before its content, such as
/// the session list at start-up. It holds still.
pub fn skeleton(p: Palette) -> Div {
    skeleton_column()
        .px(px(tokens::space::ROW_PADDING_X))
        .children(SKELETON_BARS.map(|bar| {
            div()
                .flex()
                .items_center()
                .gap(px(SKELETON_MARK_GAP))
                .child(skeleton_mark(p))
                .child(
                    div()
                        .flex_none()
                        .w(px(bar))
                        .h(px(SKELETON_BAR))
                        .rounded(px(tokens::radius::KEY))
                        .bg(rgb(p.active)),
                )
        }))
}

/// [`skeleton`] folded into the sidebar's rail: the marks alone, `left` in from the edge, where
/// the folded rows' marks will stand.
pub fn rail_skeleton(p: Palette, left: f32) -> Div {
    skeleton_column()
        .pl(px(left))
        .children(SKELETON_BARS.map(|_| skeleton_mark(p)))
}

fn skeleton_column() -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(SKELETON_ROW_GAP))
        .py(px(SKELETON_PAD_Y))
}

fn skeleton_mark(p: Palette) -> Div {
    div()
        .flex_none()
        .size(px(SKELETON_MARK))
        .rounded(px(SKELETON_MARK_RADIUS))
        .bg(rgb(p.active))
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
