//! The nine-cell page: every state in every size under the board's names, Working at rest as it
//! stands when the system asks for less motion, and the mark beside text the way a sidebar row
//! holds it.

use ch_ui::Palette;
use ch_ui::cells::{BAR, ROW, SIZES, Size, State};
use gpui_kit::{Div, ParentElement, Stateful, Styled, div, px, rgb};

use super::{caption, cell, side};
use crate::cells::mark;
use crate::widgets::eyebrow;

/// Wide enough for the longest name, "Working, at rest".
const NAME_COLUMN: f32 = 120.0;
/// Wider than the largest mark, so the sizes line up in columns.
const SIZE_COLUMN: f32 = 64.0;

pub(super) fn column(id: &'static str, p: Palette, reduce_motion: bool) -> Stateful<Div> {
    side(id, p)
        .child(eyebrow(p, "States"))
        .child(matrix(p, reduce_motion))
        .child(eyebrow(p, "In a sidebar row"))
        .child(rows(p, reduce_motion))
}

/// One row per state and one column per size. A last row holds Working still, so the comet it
/// rests as can be read beside the moving mark.
fn matrix(p: Palette, reduce_motion: bool) -> Div {
    let header = SIZES.into_iter().fold(
        div().flex().items_center().child(div().w(px(NAME_COLUMN))),
        |row, size| row.child(cell(SIZE_COLUMN, caption(p, size.side().to_string()))),
    );
    let states = State::ALL
        .into_iter()
        .map(|state| (state.label(), state, reduce_motion));
    let at_rest = std::iter::once(("Working, at rest", State::Working, true));
    states.chain(at_rest).fold(
        div().flex().flex_col().gap_1().child(header),
        |rows, (name, state, still)| {
            let row = (0usize..).zip(SIZES).fold(
                div()
                    .flex()
                    .items_center()
                    .child(cell(NAME_COLUMN, caption(p, name))),
                |row, (i, size)| {
                    let shown = mark((name, i), &p, state, size, size.side(), still);
                    row.child(cell(SIZE_COLUMN, shown))
                },
            );
            rows.child(row)
        },
    )
}

/// The mark in a slot beside a label, laid out like the sidebar's inbox rows: a 14 px slot, a
/// small gap, small text.
fn rows(p: Palette, reduce_motion: bool) -> Div {
    let row = |id: &'static str, state: State, size: Size, slot: f32, label: &'static str| {
        div()
            .flex()
            .items_center()
            .gap_2()
            .text_sm()
            .child(mark(id, &p, state, size, slot, reduce_motion))
            .child(div().text_color(rgb(p.text)).child(label))
    };
    div()
        .flex()
        .items_center()
        .gap_6()
        .child(row(
            "row-working",
            State::Working,
            ROW,
            crate::ROW_ICON,
            "Running",
        ))
        .child(row(
            "row-needs-you",
            State::NeedsYou,
            ROW,
            crate::ROW_ICON,
            "Needs you",
        ))
        .child(row(
            "row-failed",
            State::Failed,
            ROW,
            crate::ROW_ICON,
            "Failed",
        ))
        .child(row(
            "bar-working",
            State::Working,
            BAR,
            BAR.side(),
            "Working",
        ))
}
