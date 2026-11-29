//! The button page: every tone in every state, the sizes, and the board's Done state, which the
//! Copy button shows for two seconds once it has copied.
//!
//! Only the Default row answers the pointer and the keyboard. The other rows are held in their
//! state, so a still capture shows hover, press and focus. The last Copy button is live: press it
//! to see `Copied` come and go.

use ch_ui::{Palette, tokens};
use gpui_kit::{Div, ParentElement, Stateful, Styled, div, px};

use super::{caption, cell, figure, side, specs};
use crate::assets::Icon;
use crate::button_look::{Shown, Tone};
use crate::copy::CopyButton;
use crate::widgets::{copy_button, eyebrow, sized_button, sized_icon_button, specimen};

/// Wide enough for the longest state name, so the specimens line up in columns.
const STATE_COLUMN: f32 = 64.0;
/// Wide enough for the longest specimen, "Discard changes".
const TONE_COLUMN: f32 = 132.0;
/// What the live Copy button puts on the clipboard.
const COPY_SAMPLE: &str = "cargo test -p ch-session restore";

/// The board's copy for each tone: its label at rest and while its action runs.
const fn copy(tone: Tone) -> (&'static str, &'static str) {
    match tone {
        Tone::Primary => ("Land changes", "Landing"),
        Tone::Plain => ("Open diff", "Opening"),
        Tone::Ghost => ("Cancel", "Cancelling"),
        Tone::Danger => ("Discard changes", "Discarding"),
        Tone::Chip => ("Explain restore.rs", "Explain restore.rs"),
    }
}

const fn tone_name(tone: Tone) -> &'static str {
    match tone {
        Tone::Primary => "Primary",
        Tone::Plain => "Plain",
        Tone::Ghost => "Ghost",
        Tone::Danger => "Danger",
        Tone::Chip => "Prompt chip",
    }
}

pub(super) fn column(id: &'static str, p: Palette) -> Stateful<Div> {
    side(id, p)
        .child(eyebrow(p, "Button states"))
        .child(matrix(p))
        .child(eyebrow(p, "Sizes"))
        .child(sizes(p))
        .child(eyebrow(p, "Done"))
        .child(done(id, p))
}

fn matrix(p: Palette) -> Div {
    let header = Tone::ALL.into_iter().fold(
        div().flex().items_center().child(div().w(px(STATE_COLUMN))),
        |row, tone| row.child(cell(TONE_COLUMN, caption(p, tone_name(tone)))),
    );
    Shown::ALL.into_iter().fold(
        div().flex().flex_col().gap_3().child(header),
        |rows, shown| {
            let row = Tone::ALL.into_iter().fold(
                div()
                    .flex()
                    .items_center()
                    .child(cell(STATE_COLUMN, caption(p, shown.name()))),
                |row, tone| {
                    let (text, busy) = copy(tone);
                    let id = format!("{}-{}", tone_name(tone), shown.name());
                    let size = tokens::button::MEDIUM;
                    row.child(cell(
                        TONE_COLUMN,
                        specimen(p, id, text, busy, tone, size, shown),
                    ))
                },
            );
            rows.child(row)
        },
    )
}

/// The board's sizes row: the three text sizes, then one icon-only button.
fn sizes(p: Palette) -> Div {
    let sizes = [
        ("Small", tokens::button::SMALL),
        ("Medium", tokens::button::MEDIUM),
        ("Large", tokens::button::LARGE),
    ];
    sizes
        .into_iter()
        .fold(div().flex().items_center().gap_3(), |row, (name, size)| {
            row.child(sized_button(p, name, name, Tone::Plain, size, true))
        })
        .child(sized_icon_button(
            p,
            "copy-icon",
            Icon::Copy,
            "Copy",
            Tone::Plain,
            tokens::button::MEDIUM,
            true,
        ))
}

/// The board's Done state: the Copy button held on `Copied`, the same button at rest while a code
/// block is still arriving, and one that can be pressed. `theme` keeps the light and the dark live
/// button apart, so each holds its own `Copied`.
fn done(theme: &'static str, p: Palette) -> Div {
    let size = tokens::button::MEDIUM;
    let live = CopyButton::new(
        format!("copy-live-{theme}"),
        p,
        COPY_SAMPLE,
        Tone::Plain,
        size,
    );
    specs()
        .child(figure(
            p,
            copy_button(p, "copied", Tone::Plain, size, true, true),
            "Done, for two seconds",
        ))
        .child(figure(
            p,
            copy_button(p, "copy-waits", Tone::Plain, size, false, false),
            "Copy waits for the closing fence",
        ))
        .child(figure(p, live, "Press it: Copied, for two seconds"))
}
