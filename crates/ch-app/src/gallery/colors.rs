//! The colour page: the board's neutral ramp and its three hues as swatches, where each role may
//! and may not appear, and the seven session states in one line with the context warning.

use ch_core::SessionState;
use ch_ui::{Palette, cell_row, tokens};
use gpui_kit::{Div, FontWeight, ParentElement, Stateful, Styled, div, px, rgb};

use super::{caption, figure, side, specs};
use crate::cells::cells;
use crate::parts::{role_dot, status_lead};
use crate::view_model::{SESSION_STATES, status_word};
use crate::widgets::eyebrow;

/// A swatch as the board draws one: a 92 px column, a 36 px fill with an 8 px corner, its name
/// and what it is for in 11/15 type.
const SWATCH_WIDTH: f32 = 92.0;
const SWATCH_FILL: f32 = 36.0;
const SWATCH_LINE: f32 = 15.0;
const SWATCH_TEXT_GAP: f32 = 2.0;
const SWATCH_FILL_GAP: f32 = 4.0;
const SWATCH_GAP: f32 = 10.0;

/// The roles table: 12/18 type, the board's cell padding, and fixed columns that add up to its
/// 620 px minimum width.
const ROLES_LINE: f32 = 18.0;
const ROLES_COLUMNS: [f32; 3] = [116.0, 290.0, 214.0];
const ROLES_PAD_RIGHT: f32 = 20.0;
const ROLES_PAD_Y: f32 = 8.0;
const ROLES_HEAD_PAD: f32 = 6.0;
const ROLE_DOT_GAP: f32 = 8.0;

/// The states line: 10 px between lines when it wraps, 20 px across, 6 px between a mark and
/// its word.
const STATES_GAP_X: f32 = 20.0;
const STATES_GAP_Y: f32 = 10.0;
const STATE_MARK_GAP: f32 = 6.0;
/// The share of the context the board's warning shows: nine cells of ten, amber.
const NEARLY_FULL: u8 = 86;

pub(super) fn column(id: &'static str, p: Palette, reduce_motion: bool) -> Stateful<Div> {
    side(id, p)
        .child(eyebrow(p, "Colour roles"))
        .child(caption(
            p,
            "A neutral ramp does almost all the work. The accent is ink: what is live moves, and \
             nothing in the shell is coloured for decoration. One signal colour says something \
             needs you. Red says something failed. Work that finished normally stays neutral.",
        ))
        .child(
            specs()
                .child(figure(
                    p,
                    swatches(p, &ramp(p)),
                    "The neutral ramp, with a slight cool bias. Closer is never darker in either \
                     theme: shell, canvas, raised; in light the canvas and a raised card are both \
                     white, and the card's edge sets it apart. Text is 7:1 or better on every \
                     ground; muted and faint text 4.5:1 or better.",
                ))
                .child(figure(
                    p,
                    swatches(p, &hues(p)),
                    "The three hues. These swatches are the only place on the page where one is a \
                     fill this large.",
                ))
                .child(figure(
                    p,
                    roles_table(p),
                    "Budget: outside diffs, a view shows the signal and, only when something \
                     failed, red. A hue is never the only signal: the pattern or the words say \
                     the same thing.",
                ))
                .child(figure(
                    p,
                    states_line(p, reduce_motion),
                    "The seven session states and the context warning. Starting and Running take \
                     the ring, because work is in flight; the others are still patterns in the \
                     same nine cells, two hues.",
                )),
        )
}

/// The board's neutral ramp, from the shell to the text: name, colour and what it is for.
fn ramp(p: Palette) -> [(&'static str, u32, &'static str); 9] {
    [
        ("Shell", p.surface, "sidebar, inspector"),
        ("Canvas", p.bg, "the thread"),
        ("Raised", p.elevated, "cards, composer"),
        ("Hover", p.hover, "rows, quiet buttons"),
        ("Active", p.active, "pressed, selected"),
        ("Strong line", p.border_strong, "control edges"),
        ("Faint", p.text_faint, "times, hints"),
        ("Muted", p.text_muted, "secondary text"),
        ("Text and ink", p.text, "text, main button"),
    ]
}

/// The board's three hues. Added is the colour of the `+N` count and added lines, not the tint
/// behind them.
fn hues(p: Palette) -> [(&'static str, u32, &'static str); 3] {
    [
        ("Signal", p.signal, "needs you"),
        ("Danger", p.danger, "failed, destructive"),
        ("Added", p.success, "diffs only"),
    ]
}

/// The board's roles: name, the colour of its dot, where it may appear and where it may not.
fn roles(p: Palette) -> [(&'static str, u32, &'static str, &'static str); 4] {
    [
        (
            "Ink (accent)",
            p.text,
            "Running and writing marks, the review mark, the focus ring, links (underlined), the \
             main button",
            "It is never tinted: there is no accent hue",
        ),
        (
            "Signal",
            p.signal,
            "The needs-you mark, medium-risk cells, a warning icon, the context meter from 80%",
            "Fills, borders, sentences, selected rows",
        ),
        (
            "Danger",
            p.danger,
            "The failed mark, high-risk cells, an error icon, a failure count, the label of a \
             destructive button",
            "Fills, borders. Deny is not destructive, so it is not red",
        ),
        (
            "Added",
            p.success,
            "The +N count and added lines in a diff, next to red for removed",
            "Success states. \"14 passed\" and \"Landed\" are neutral",
        ),
    ]
}

/// The word the board's states line gives a state. A session waiting on review reads as ready
/// for it there; the status chip says `Needs review`.
fn state_word(state: SessionState) -> &'static str {
    match state {
        SessionState::NeedsReview => "Ready for review",
        _ => status_word(state),
    }
}

/// A row of swatches, each a fill over its name and what it is for.
fn swatches(p: Palette, list: &[(&'static str, u32, &'static str)]) -> Div {
    list.iter().fold(
        div().flex().flex_wrap().gap(px(SWATCH_GAP)),
        |row, &(name, color, used)| {
            row.child(
                div()
                    .w(px(SWATCH_WIDTH))
                    .flex()
                    .flex_col()
                    .gap(px(SWATCH_TEXT_GAP))
                    .text_size(px(tokens::text::CAPTION.size))
                    .line_height(px(SWATCH_LINE))
                    .text_color(rgb(p.text_muted))
                    .child(
                        div()
                            .h(px(SWATCH_FILL))
                            .mb(px(SWATCH_FILL_GAP))
                            .rounded(px(tokens::radius::CONTROL))
                            .border_1()
                            .border_color(rgb(p.border))
                            .bg(rgb(color)),
                    )
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(p.text))
                            .child(name),
                    )
                    .child(used),
            )
        },
    )
}

/// The roles table: a header row, then one row per role with a rule above it.
fn roles_table(p: Palette) -> Div {
    let [first, middle, last] = ROLES_COLUMNS;
    let head = |width: f32, text: &'static str| {
        div()
            .w(px(width))
            .flex_none()
            .pr(px(ROLES_PAD_RIGHT))
            .pb(px(ROLES_HEAD_PAD))
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgb(p.text_faint))
            .child(text)
    };
    let header = div()
        .flex()
        .child(head(first, "Role"))
        .child(head(middle, "Where it may appear"))
        .child(head(last, "Where it may not"));
    roles(p).into_iter().fold(
        div()
            .flex()
            .flex_col()
            .text_size(px(tokens::text::META.size))
            .line_height(px(ROLES_LINE))
            .child(header),
        |table, (name, dot, may, may_not)| {
            let role = div()
                .flex()
                .items_center()
                .gap(px(ROLE_DOT_GAP))
                .whitespace_nowrap()
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(p.text))
                .child(role_dot(dot))
                .child(name);
            table.child(
                div()
                    .flex()
                    .items_start()
                    .border_t_1()
                    .border_color(rgb(p.border))
                    .child(role_cell(first, role))
                    .child(role_cell(middle, may).text_color(rgb(p.text_muted)))
                    .child(role_cell(last, may_not).text_color(rgb(p.text_muted))),
            )
        },
    )
}

/// One cell of the roles table, at its column's width with the board's padding.
fn role_cell(width: f32, child: impl gpui_kit::IntoElement) -> Div {
    div()
        .w(px(width))
        .flex_none()
        .pr(px(ROLES_PAD_RIGHT))
        .py(px(ROLES_PAD_Y))
        .child(child)
}

/// Each session state's mark and word, then the meter's cells when the context is nearly full.
fn states_line(p: Palette, reduce_motion: bool) -> Div {
    let item = || div().flex().items_center().gap(px(STATE_MARK_GAP));
    let line = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(px(STATES_GAP_X))
        .gap_y(px(STATES_GAP_Y))
        .text_size(px(tokens::text::META.size))
        .line_height(px(tokens::text::META.line))
        .text_color(rgb(p.text_muted));
    SESSION_STATES
        .into_iter()
        .enumerate()
        .fold(line, |line, (i, state)| {
            line.child(
                item()
                    .child(status_lead(("state-line", i), p, state, reduce_motion))
                    .child(state_word(state)),
            )
        })
        .child(
            item()
                .child(cells(
                    "nearly-full",
                    &p,
                    &cell_row::meter(NEARLY_FULL),
                    reduce_motion,
                ))
                .child("Context nearly full"),
        )
}

#[cfg(test)]
mod tests {
    use ch_core::SessionState;
    use ch_ui::{DARK, LIGHT, cell_row};

    use super::{NEARLY_FULL, ROLES_COLUMNS, hues, ramp, roles, state_word};
    use crate::view_model::{SESSION_STATES, status_word};

    #[test]
    fn the_ramp_is_nine_neutrals_and_holds_no_hue() {
        for p in [LIGHT, DARK] {
            let ramp = ramp(p);
            let hues = hues(p).map(|(_, color, _)| color);
            let mut colors: Vec<u32> = ramp.iter().map(|&(_, color, _)| color).collect();
            assert!(colors.iter().all(|color| !hues.contains(color)));
            // In light the canvas and a raised card are both white, so the ramp names eight
            // distinct colours there and nine in dark.
            colors.sort_unstable();
            colors.dedup();
            assert!(colors.len() >= ramp.len() - 1, "{colors:x?}");
        }
    }

    #[test]
    fn added_is_the_counts_colour_not_the_tint_behind_a_line() {
        for p in [LIGHT, DARK] {
            assert_eq!(hues(p)[2].1, p.success);
            assert_ne!(hues(p)[2].1, p.add);
        }
    }

    #[test]
    fn the_role_dots_are_ink_and_the_three_hues() {
        for p in [LIGHT, DARK] {
            let dots = roles(p).map(|(_, dot, _, _)| dot);
            let hues = hues(p).map(|(_, color, _)| color);
            assert_eq!(dots[0], p.text);
            assert_eq!(dots[1..], hues);
        }
    }

    #[test]
    fn the_roles_table_is_as_wide_as_the_boards() {
        assert!((ROLES_COLUMNS.iter().sum::<f32>() - 620.0).abs() < f32::EPSILON);
    }

    #[test]
    fn the_states_line_names_each_state_as_the_board_does() {
        let words: Vec<_> = SESSION_STATES.into_iter().map(state_word).collect();
        assert_eq!(
            words,
            [
                "Idle",
                "Starting",
                "Running",
                "Needs you",
                "Ready for review",
                "Landed",
                "Failed"
            ]
        );
        assert_eq!(status_word(SessionState::NeedsReview), "Needs review");
    }

    #[test]
    fn the_warning_shows_nine_amber_cells_of_ten() {
        let row = cell_row::meter(NEARLY_FULL);
        assert_eq!(row, cell_row::meter(86));
        assert!(cell_row::meter_words(NEARLY_FULL).ends_with("nearly full"));
    }
}
