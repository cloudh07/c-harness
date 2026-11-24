//! The button page: every tone in every state, the sizes, and the three callouts.
//!
//! Only the Default row answers the pointer and the keyboard. The other rows are held in their
//! state, so a still capture shows hover, press and focus.

use ch_ui::{Palette, tokens};
use gpui_kit::{Div, ParentElement, Stateful, Styled, div, px};

use super::{caption, cell, side};
use crate::assets::Icon;
use crate::button_look::{Shown, Tone};
use crate::widgets::{banner, eyebrow, sized_button, sized_icon_button, specimen};

/// Wide enough for the longest state name, so the specimens line up in columns.
const STATE_COLUMN: f32 = 64.0;
/// Wide enough for the longest specimen, "Discard changes".
const TONE_COLUMN: f32 = 132.0;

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
        .child(eyebrow(p, "Callouts"))
        .child(callouts(p))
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

fn sizes(p: Palette) -> Div {
    let sizes = [
        ("Small", tokens::button::SMALL),
        ("Medium", tokens::button::MEDIUM),
        ("Large", tokens::button::LARGE),
    ];
    let row = sizes
        .into_iter()
        .fold(div().flex().items_center().gap_3(), |row, (name, size)| {
            row.child(sized_button(p, name, name, Tone::Plain, size, true))
        });
    [tokens::button::SMALL, tokens::button::MEDIUM]
        .into_iter()
        .enumerate()
        .fold(row, |row, (i, size)| {
            row.child(sized_icon_button(
                p,
                ("open-ghost", i),
                Icon::ExternalLink,
                "Open in the browser",
                Tone::Ghost,
                size,
                true,
            ))
            .child(sized_icon_button(
                p,
                ("open-plain", i),
                Icon::ExternalLink,
                "Open in the browser",
                Tone::Plain,
                size,
                true,
            ))
        })
}

fn callouts(p: Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(banner(
            p,
            p.accent,
            "Prompts and file contents go to the model provider you chose.",
            "Nothing else leaves this machine.",
        ))
        .child(banner(
            p,
            p.signal,
            "The working tree changed since this diff was made.",
            "Reload it before you review.",
        ))
        .child(banner(
            p,
            p.danger,
            "The agent stopped: the provider refused the key.",
            "Check it in Settings, then send the prompt again.",
        ))
}
