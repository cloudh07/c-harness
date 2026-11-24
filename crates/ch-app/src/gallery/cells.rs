//! The nine-cell page: every state in every size under the board's names, the three moving
//! states as they rest when the system asks for less motion, the mark beside text the way a
//! sidebar row holds it, and the same cells in a row as the meter, a risk chip and a trace's
//! strip count with them.

use ch_ui::Palette;
use ch_ui::cell_row::{Risk, Step, strip};
use ch_ui::cells::{BAR, ROW, SIZES, Size, State};
use ch_ui::tokens;
use gpui_kit::{Div, ParentElement, Stateful, Styled, div, px, rgb};

use super::{caption, cell, side};
use crate::cells::mark;
use crate::parts::{cell_line, meter, risk_chip};
use crate::widgets::eyebrow;

/// Wide enough for the longest name, "Ready for review".
const NAME_COLUMN: f32 = 120.0;
/// Wider than the largest mark, so the sizes line up in columns.
const SIZE_COLUMN: f32 = 64.0;
/// The board's gaps between specimens on one line: 20 px across for the stills, 24 px for the
/// rows of cells.
const STILLS_GAP: f32 = 20.0;
const ROWS_GAP: f32 = 24.0;
/// A mark and its name in the stills, from the board.
const STILL_LABEL_GAP: f32 = 6.0;

pub(super) fn column(id: &'static str, p: Palette, reduce_motion: bool) -> Stateful<Div> {
    side(id, p)
        .child(eyebrow(p, "States"))
        .child(matrix(p, reduce_motion))
        .child(eyebrow(p, "Motion reduced"))
        .child(stills(p))
        .child(eyebrow(p, "In a sidebar row"))
        .child(rows(p, reduce_motion))
        .child(eyebrow(p, "Cells in a row"))
        .child(lines(p, reduce_motion))
}

/// One row per state and one column per size.
fn matrix(p: Palette, reduce_motion: bool) -> Div {
    let header = SIZES.into_iter().fold(
        div().flex().items_center().child(div().w(px(NAME_COLUMN))),
        |row, size| row.child(cell(SIZE_COLUMN, caption(p, size.side().to_string()))),
    );
    State::ALL.into_iter().fold(
        div().flex().flex_col().gap_1().child(header),
        |rows, state| {
            let name = state.label();
            let row = (0usize..).zip(SIZES).fold(
                div()
                    .flex()
                    .items_center()
                    .child(cell(NAME_COLUMN, caption(p, name))),
                |row, (i, size)| {
                    let shown = mark((name, i), &p, state, size, size.side(), reduce_motion);
                    row.child(cell(SIZE_COLUMN, shown))
                },
            );
            rows.child(row)
        },
    )
}

/// The board's reduced-motion specimen: the orbit rests as a comet, the sweep as a dash and the
/// typing as two lines, at 16 px, whatever the system asks for.
fn stills(p: Palette) -> Div {
    let style = tokens::text::META;
    [State::Working, State::Waiting, State::Writing]
        .into_iter()
        .fold(
            div()
                .flex()
                .items_center()
                .gap(px(STILLS_GAP))
                .text_size(px(style.size))
                .line_height(px(style.line))
                .text_color(rgb(p.text_muted)),
            |line, state| {
                let id = ("still", state as usize);
                line.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(STILL_LABEL_GAP))
                        .child(mark(id, &p, state, BAR, BAR.side(), true))
                        .child(state.label()),
                )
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

/// The board's cell-row specimen: ten cells for the context, three for a risk level and one for
/// each step of a trace, plus a running step that blinks.
fn lines(p: Palette, reduce_motion: bool) -> Div {
    let (done, failed, running) = (Step::Done, Step::Failed, Step::Running);
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(ROWS_GAP))
        .child(meter("meter", p, 38, None))
        .child(risk_chip("risk-medium", p, Risk::Medium))
        .child(risk_chip("risk-high", p, Risk::High))
        .child(cell_line(
            "strip-failed",
            p,
            &strip(&[done, done, done, failed]),
            "4 steps, one failed",
            reduce_motion,
        ))
        .child(cell_line(
            "strip-running",
            p,
            &strip(&[done, done, done, running]),
            "4 steps, one running",
            reduce_motion,
        ))
}
