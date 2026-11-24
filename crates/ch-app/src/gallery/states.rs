//! The state page: the board's state matrix, one control per row held in each state with the
//! state's name under it; the status chips, one per state the core reports; and controls that
//! can be used: a segmented control, to see its thumb slide and its arrow keys, and the
//! composer's prompt chips, to see their hover and press.

use ch_ui::{Palette, tokens};
use gpui_kit::{AnyView, Div, IntoElement, ParentElement, Stateful, Styled, div, px};

use super::{caption, side};
use crate::button_look::{Shown, Tone};
use crate::parts::status_chip;
use crate::seg;
use crate::view_model::SESSION_STATES;
use crate::widgets::{Run, eyebrow, prompt_chip, prompt_specimen, specimen};

/// The board's gaps in the matrix: 14 px between lines when a row wraps, 24 px across.
const ROW_GAP: f32 = 14.0;
const COLUMN_GAP: f32 = 24.0;
/// Between a control and the name of the state it is held in.
const LABEL_GAP: f32 = 6.0;
/// Between the parts of a row that are not a matrix, such as the status chips.
const INLINE_GAP: f32 = 8.0;
/// Between a figure and its caption.
const CAPTION_GAP: f32 = 8.0;

/// The choices the board's matrix holds the segmented control on.
const SEG_LABELS: [&str; 2] = ["Changes", "Checks"];
/// The label the board holds the prompt chip on.
const PROMPT_SPECIMEN: &str = "Explain restore.rs";
/// The prompt chips the board's composer offers on an empty thread.
const PROMPTS: [&str; 3] = [
    "Find why the restore test fails on Windows",
    "Explain what restore.rs does",
    "Add a test for the slow-disk case",
];

pub(super) fn column(
    id: &'static str,
    p: Palette,
    live: AnyView,
    reduce_motion: bool,
) -> Stateful<Div> {
    side(id, p)
        .child(eyebrow(p, "State matrix"))
        .child(figure(
            p,
            matrix_row(p, |shown| {
                specimen(
                    p,
                    format!("open-diff-{}", shown.name()),
                    "Open diff",
                    "Open diff",
                    Tone::Plain,
                    tokens::button::MEDIUM,
                    shown,
                )
            }),
            "Button, plain",
        ))
        .child(figure(
            p,
            matrix_row(p, |shown| {
                prompt_specimen(
                    p,
                    format!("prompt-{}", shown.name()),
                    PROMPT_SPECIMEN,
                    shown,
                )
            }),
            "Prompt chip: the one chip that can be pressed, so it is taller than a label chip",
        ))
        .child(figure(
            p,
            matrix_row(p, |shown| {
                seg::specimen(p, shown.name(), &SEG_LABELS, shown)
            }),
            "Segmented control: hover and pressed act on the option that is not chosen, focus on \
             the one that is, and loading marks the option whose content is still coming",
        ))
        .child(eyebrow(p, "Status chip"))
        .child(figure(
            p,
            statuses(p, reduce_motion),
            "The seven session states the core reports, in its order",
        ))
        .child(eyebrow(p, "Live"))
        .child(div().flex().child(live))
        .child(prompts(p))
}

/// `body` with a small faint caption under it, as the board's figures have.
fn figure(p: Palette, body: impl IntoElement, text: &'static str) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(CAPTION_GAP))
        .child(body)
        .child(caption(p, text))
}

/// One control in every state, each over its name, wrapping as the board's matrix does.
fn matrix_row<E: IntoElement>(p: Palette, held: impl Fn(Shown) -> E) -> Div {
    Shown::ALL.into_iter().fold(
        div()
            .flex()
            .flex_wrap()
            .items_end()
            .gap_x(px(COLUMN_GAP))
            .gap_y(px(ROW_GAP)),
        |row, shown| {
            row.child(
                div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap(px(LABEL_GAP))
                    .child(held(shown))
                    .child(caption(p, shown.name())),
            )
        },
    )
}

/// A status chip for each state, in the core's order.
fn statuses(p: Palette, reduce_motion: bool) -> Div {
    SESSION_STATES
        .into_iter()
        .enumerate()
        .fold(inline(), |row, (i, state)| {
            row.child(status_chip(("status", i), p, state, reduce_motion))
        })
}

/// The composer's prompt chips, ready to be pressed.
fn prompts(p: Palette) -> Div {
    PROMPTS
        .into_iter()
        .enumerate()
        .fold(inline(), |row, (i, text)| {
            row.child(prompt_chip(p, ("prompt-live", i), text, Run::Ready))
        })
}

/// A row that wraps, its parts centred on one line, as the board's inline figures are.
fn inline() -> Div {
    div().flex().flex_wrap().items_center().gap(px(INLINE_GAP))
}
