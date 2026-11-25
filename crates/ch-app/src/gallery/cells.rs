//! The nine-cell page: every state in every size under the board's names, one mark changing
//! from state to state, the three moving states as they rest when the system asks for less
//! motion, the mark beside text the way a sidebar row holds it, and the same cells in a row as
//! the meter, a risk chip and a trace's strip count with them.

use std::time::Duration;

use ch_ui::Palette;
use ch_ui::cell_row::{Risk, Step, strip};
use ch_ui::cells::{BAR, HERO, ROW, SIZES, STRIP, Size, State};
use ch_ui::tokens;
use gpui_kit::{
    AnyView, Context, Div, IntoElement, ParentElement, Render, Stateful, Styled, Task, Window, div,
    px, rgb,
};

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
/// The board's alphabet: 20 px between lines when it wraps, 28 px across, 10 px between a mark
/// and its name.
const ALPHABET_GAP_X: f32 = 28.0;
const ALPHABET_GAP_Y: f32 = 20.0;
const ALPHABET_LABEL_GAP: f32 = 10.0;
/// The seven states the board's alphabet shows. Writing is the agent's own activity in the
/// thread, not a state a session rests in, so the alphabet leaves it out.
const ALPHABET: [State; 7] = [
    State::Idle,
    State::Waiting,
    State::Working,
    State::NeedsYou,
    State::Review,
    State::Landed,
    State::Failed,
];

/// How long the morph specimen holds each state, from the board.
const MORPH_EVERY: Duration = Duration::from_millis(1800);
/// The morph specimen's word column, wide enough that the mark does not shift as names change,
/// and its gap to the mark, both from the board.
const MORPH_WORD: f32 = 120.0;
const MORPH_GAP: f32 = 16.0;

/// `morph` is a [`StateMorph`] in this column's palette.
pub(super) fn column(
    id: &'static str,
    p: Palette,
    morph: AnyView,
    reduce_motion: bool,
) -> Stateful<Div> {
    side(id, p)
        .child(eyebrow(p, "Alphabet"))
        .child(alphabet(p, reduce_motion))
        .child(eyebrow(p, "State morph"))
        .child(morph)
        .child(eyebrow(p, "States"))
        .child(matrix(p, reduce_motion))
        .child(eyebrow(p, "Motion reduced"))
        .child(stills(p))
        .child(eyebrow(p, "In a sidebar row"))
        .child(rows(p, reduce_motion))
        .child(eyebrow(p, "Cells in a row"))
        .child(lines(p, reduce_motion))
}

/// The board's alphabet, as its header sets it: each state's mark at 32 px over its name.
fn alphabet(p: Palette, reduce_motion: bool) -> Div {
    let style = tokens::text::META;
    ALPHABET.into_iter().fold(
        div()
            .flex()
            .flex_wrap()
            .gap_x(px(ALPHABET_GAP_X))
            .gap_y(px(ALPHABET_GAP_Y))
            .py_1()
            .text_size(px(style.size))
            .line_height(px(style.line))
            .text_color(rgb(p.text_muted)),
        |line, state| {
            let id = ("alphabet", state as usize);
            line.child(
                div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap(px(ALPHABET_LABEL_GAP))
                    .child(mark(id, &p, state, STRIP, STRIP.side(), reduce_motion))
                    .child(state.label()),
            )
        },
    )
}

/// The board's morph specimen: one 48 px mark going through the alphabet a state at a time, so
/// each change can be watched running cell by cell. When less motion is asked for it does not
/// start, and rests on the first state.
pub(super) struct StateMorph {
    palette: Palette,
    /// Which state of the alphabet is shown.
    shown: usize,
    /// Moves the specimen on every [`MORPH_EVERY`]; dropping it with the view stops it.
    _cycle: Task<()>,
}

impl StateMorph {
    pub(super) fn new(palette: Palette, cx: &mut Context<Self>) -> Self {
        let cycle = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(MORPH_EVERY).await;
                // Fails only when the specimen is gone, and then there is nothing to move on.
                if this.update(cx, StateMorph::step).is_err() {
                    break;
                }
            }
        });
        Self {
            palette,
            shown: 0,
            _cycle: cycle,
        }
    }

    fn step(&mut self, cx: &mut Context<Self>) {
        if cx.reduce_motion() {
            return;
        }
        self.shown = next(self.shown);
        cx.notify();
    }
}

/// The state after `shown` in the alphabet, back to the first after the last.
fn next(shown: usize) -> usize {
    (shown + 1) % ALPHABET.len()
}

impl Render for StateMorph {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (p, state) = (self.palette, ALPHABET[self.shown]);
        let style = tokens::text::UI;
        div()
            .flex()
            .items_center()
            .gap(px(MORPH_GAP))
            .py_1()
            .text_size(px(style.size))
            .line_height(px(style.line))
            .text_color(rgb(p.text))
            .child(mark(
                "morph",
                &p,
                state,
                HERO,
                HERO.side(),
                cx.reduce_motion(),
            ))
            .child(div().min_w(px(MORPH_WORD)).child(state.label()))
    }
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

#[cfg(test)]
mod tests {
    use ch_ui::cells::State;

    use super::{ALPHABET, next};

    #[test]
    fn the_morph_specimen_walks_the_alphabet_and_starts_over() {
        let walked: Vec<usize> = std::iter::successors(Some(0), |&shown| Some(next(shown)))
            .take(ALPHABET.len() + 1)
            .collect();
        assert_eq!(walked, [0, 1, 2, 3, 4, 5, 6, 0]);
    }

    #[test]
    fn the_alphabet_is_every_state_but_writing_in_order() {
        let expected: Vec<State> = State::ALL
            .into_iter()
            .filter(|&state| state != State::Writing)
            .collect();
        assert_eq!(ALPHABET.to_vec(), expected);
    }
}
