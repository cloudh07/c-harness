//! The thread's one-line rows as the board draws them: a tool call and its unfolded output, the
//! marker a checkpoint leaves above its prompt, the activity line while a turn is in flight, a
//! settled line once it is over, and the card a new session opens on.
//!
//! Every row shares [`line`]: 28 px tall, 8 px in from each side and a 16 px slot before the
//! words, holding a 16 px icon, the 11 px mark with 2 px before and 3 px after it, or the 14 px
//! ring with 1 px either side, so the words of every row start at the same place. Icons in these
//! rows are faint and the words muted; only a file or a command named in a sentence is in the
//! text colour.

use std::time::Instant;

use ch_ui::Palette;
use ch_ui::cells::{HERO, ROW, State};
use ch_ui::thread::{checkpoint, detail, empty, line};
use ch_ui::tokens::{self, TextStyle};
use gpui_kit::base::Button;
use gpui_kit::{
    App, Div, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement, RenderOnce,
    SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div, px, rgb,
};

use crate::assets::{Icon, icon};
use crate::cells::mark;
use crate::parts::tabular;
use crate::ring::turning;
use crate::view_model::row_time;
use crate::widgets::{MONO, Tone, sized_button};

/// The space between a sentence's words and the file or command it names: the width of a space
/// in the row's text.
pub(crate) const CODE_GAP: f32 = 4.0;
/// The space either side of the ring in a row's slot, so the 14 px ring fills the 16 px slot.
const RING_MARGIN: f32 = (line::SLOT - ch_ui::ring::MD) / 2.0;
/// Keeps a failure's count and the time after it on one line.
const NBSP: char = '\u{a0}';
/// The minus sign before the lines an edit removed, as wide as the plus before the lines it
/// added.
const MINUS: char = '\u{2212}';
/// The checkpoint marker's button.
pub const RESTORE: &str = "Restore";

/// What stands in a tool row's slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lead {
    /// The tool's icon, or the chevron of a row that is open.
    Icon(Icon),
    /// The ring, while the call runs.
    Running,
}

/// What a tool row ends with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Out {
    /// A check: the call went through and has nothing more to say.
    Done,
    /// A time or a result, in faint figures of equal width.
    Text(SharedString),
    /// The failure's words in red, then anything after them faint, such as the time it took.
    Failed {
        words: SharedString,
        tail: Option<SharedString>,
    },
    /// The lines an edit added, in green, and removed, in red.
    Diff { added: u32, removed: u32 },
}

/// `element` in the size and line height of `style`.
pub(crate) fn typed<E: Styled>(element: E, style: TextStyle) -> E {
    element
        .text_size(px(style.size))
        .line_height(px(style.line))
}

/// The row every line in the thread starts from: its slot and words on one centred line.
pub(crate) fn row_line(p: Palette) -> Div {
    typed(div(), line::TEXT)
        .flex()
        .items_center()
        .gap(px(line::GAP))
        .px(px(line::PAD_X))
        .text_color(rgb(p.text_muted))
        .whitespace_nowrap()
}

/// The nine-cell mark in a row's slot.
fn row_mark(id: impl Into<ElementId>, p: Palette, state: State, reduce_motion: bool) -> Div {
    div()
        .flex_none()
        .ml(px(line::MARK_LEFT))
        .mr(px(line::MARK_RIGHT))
        .child(mark(id, &p, state, ROW, ROW.side(), reduce_motion))
}

/// The end of a row, where its faint figures go.
fn out_box(p: Palette) -> Div {
    typed(div(), line::OUT)
        .flex_none()
        .text_color(rgb(p.text_faint))
        .font_features(tabular())
}

/// The faint figures at the end of a row.
pub(crate) fn out_text(p: Palette, text: impl Into<SharedString>) -> Div {
    out_box(p).child(text.into())
}

/// How long an activity line has been at it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Elapsed {
    /// A time already written out, as the gallery shows one.
    Fixed(SharedString),
    /// Counted from the first frame that drew this key, so the count starts again when the key
    /// changes. The caller redraws the line at least once a second.
    Since(ElementId),
}

/// The line that says what a turn in flight is doing: its mark, the words, and how long it has
/// been at it when that is worth saying.
pub fn activity(
    id: impl Into<ElementId>,
    p: Palette,
    state: State,
    words: impl Into<SharedString>,
    elapsed: Option<Elapsed>,
    reduce_motion: bool,
) -> Div {
    row_line(p)
        .min_h(px(line::HEIGHT))
        .child(row_mark(id, p, state, reduce_motion))
        .child(div().min_w_0().child(words.into()))
        .children(elapsed.map(|elapsed| elapsed_out(p, elapsed)))
}

/// The faint time at the end of a row, written out or counting.
pub(crate) fn elapsed_out(p: Palette, elapsed: Elapsed) -> Div {
    match elapsed {
        Elapsed::Fixed(time) => out_text(p, time),
        Elapsed::Since(key) => div().flex_none().child(Clock { key, palette: p }),
    }
}

/// The time since `key` was first drawn, as the sidebar writes a time.
#[derive(IntoElement)]
struct Clock {
    key: ElementId,
    palette: Palette,
}

impl RenderOnce for Clock {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let start = window.use_keyed_state(self.key, cx, |_, _| Instant::now());
        let secs = start.read(cx).elapsed().as_secs();
        out_text(self.palette, row_time(secs))
    }
}

/// A line that says how something ended, after a faint icon: a checkpoint restored, a turn
/// stopped.
pub fn settled(p: Palette, glyph: Icon, words: impl Into<SharedString>) -> Div {
    row_line(p)
        .min_h(px(line::HEIGHT))
        .child(icon(glyph, px(line::SLOT), p.text_faint))
        .child(div().min_w_0().child(words.into()))
}

/// One tool call: its icon or the ring, the sentence it reads as, the file or command that
/// sentence names, and how it ended. It takes the hover tone under the pointer.
pub fn tool_row(
    id: impl Into<ElementId>,
    p: Palette,
    lead: Lead,
    words: impl Into<SharedString>,
    code: Option<SharedString>,
    out: Out,
    reduce_motion: bool,
) -> Stateful<Div> {
    let slot = match lead {
        Lead::Icon(glyph) => icon(glyph, px(line::SLOT), p.text_faint).into_any_element(),
        Lead::Running => div()
            .flex_none()
            .mx(px(RING_MARGIN))
            .child(turning(
                "ring",
                ch_ui::ring::MD,
                p.text_muted,
                reduce_motion,
            ))
            .into_any_element(),
    };
    row_line(p)
        .id(id)
        .h(px(line::HEIGHT))
        .rounded(px(line::RADIUS))
        .hover(move |row| row.bg(rgb(p.hover)))
        .child(slot)
        .child(what(p, words.into(), code))
        .child(ending(p, out).ml_auto())
}

/// The sentence of a row, with the file or command it names in code type after it. It is as wide
/// as its words, so anything after it follows on; the code is cut short with an ellipsis when the
/// row runs out of room.
pub(crate) fn what(p: Palette, words: SharedString, code: Option<SharedString>) -> Div {
    div()
        .flex()
        .min_w_0()
        .items_center()
        .gap(px(CODE_GAP))
        .overflow_hidden()
        .child(div().flex_none().child(words))
        .children(code.map(|code| {
            typed(div(), line::CODE)
                .min_w_0()
                .font_family(MONO)
                .text_color(rgb(p.text))
                .truncate()
                .child(code)
        }))
}

/// How a row ends, as [`Out`] says.
pub(crate) fn ending(p: Palette, out: Out) -> Div {
    match out {
        Out::Done => div().flex_none().flex().items_center().child(icon(
            Icon::Check,
            px(line::SLOT),
            p.text_faint,
        )),
        Out::Text(text) => out_text(p, text),
        Out::Failed { words, tail } => out_box(p)
            .flex()
            .items_center()
            .child(div().text_color(rgb(p.danger)).child(words))
            .children(tail.map(|tail| format!("{NBSP}{tail}"))),
        Out::Diff { added, removed } => out_box(p)
            .flex()
            .items_center()
            .child(div().text_color(rgb(p.success)).child(format!("+{added}")))
            .child(
                div()
                    .text_color(rgb(p.danger))
                    .child(format!("{NBSP}{MINUS}{removed}")),
            ),
    }
}

/// A tool's output unfolded under its row, in code type, lined up with the row's words. A line
/// wider than the thread scrolls across rather than wrapping.
pub fn tool_detail(
    id: impl Into<ElementId>,
    p: Palette,
    lines: impl IntoIterator<Item = impl Into<SharedString>>,
) -> Stateful<Div> {
    let block = typed(div(), detail::TEXT)
        .id(id)
        .mt(px(detail::TOP))
        .ml(px(detail::LEFT))
        .px(px(detail::PAD_X))
        .py(px(detail::PAD_Y))
        .rounded(px(detail::RADIUS))
        .bg(rgb(p.surface))
        .font_family(MONO)
        .text_color(rgb(p.text_muted))
        .overflow_x_scroll();
    lines.into_iter().fold(block, |block, text| {
        block.child(div().whitespace_nowrap().child(text.into()))
    })
}

/// The line a checkpoint marker is drawn on: faint, small and 24 px tall.
fn checkpoint_line(p: Palette) -> Div {
    typed(div(), checkpoint::TEXT)
        .flex()
        .items_center()
        .gap(px(checkpoint::GAP))
        .h(px(checkpoint::HEIGHT))
        .px(px(checkpoint::PAD_X))
        .text_color(rgb(p.text_faint))
        .whitespace_nowrap()
}

/// The checkpoint's name, a step darker than the words around it.
fn checkpoint_name(p: Palette, text: String) -> Div {
    div()
        .flex_none()
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(p.text_muted))
        .child(text)
}

/// The hairline that runs from a checkpoint's words to the edge of the thread.
fn rule(p: Palette) -> Div {
    div().flex_1().h(px(checkpoint::RULE)).bg(rgb(p.border))
}

/// The marker above the prompt that checkpoint `number` was taken before, with `restore` at the
/// end of its rule.
pub fn checkpoint_marker(p: Palette, number: u32, restore: impl IntoElement) -> Div {
    checkpoint_line(p)
        .child(
            div()
                .flex_none()
                .size(px(checkpoint::NOTCH))
                .rounded(px(checkpoint::NOTCH_RADIUS))
                .bg(rgb(p.text_faint)),
        )
        .child(checkpoint_name(p, format!("Checkpoint {number}")))
        .child(div().flex_none().child("before this prompt"))
        .child(rule(p))
        .child(restore)
}

/// The marker's Restore button: small and ghost, so it stays quiet on a line that is read past.
/// It is off while the runner cannot restore, e.g. while the agent is running.
pub fn restore_button(p: Palette, id: impl Into<ElementId>, enabled: bool) -> Button {
    sized_button(p, id, RESTORE, Tone::Ghost, tokens::button::SMALL, enabled)
}

/// The marker while checkpoint `number` is being restored: the ring takes the notch's place and
/// the button goes, since it cannot be pressed twice.
pub fn restoring_marker(
    id: impl Into<ElementId>,
    p: Palette,
    number: u32,
    reduce_motion: bool,
) -> Div {
    checkpoint_line(p)
        .child(turning(id, ch_ui::ring::SM, p.text_faint, reduce_motion))
        .child(checkpoint_name(p, format!("Restoring checkpoint {number}")))
        .child(rule(p))
}

/// The marks the empty thread explains, with the words that explain them.
const KEYS: [(State, &str); 3] = [
    (State::Working, "Going round: the agent is working"),
    (State::NeedsYou, "Full and amber: it is waiting for you"),
    (State::Review, "Half filled: changes are ready for review"),
];
pub const EMPTY_TITLE: &str = "Describe the task to start";
pub const EMPTY_DESCRIPTION: &str = "The agent works in the session's own working copy.";

/// The card a session with nothing sent yet shows: the large mark at rest, what to do, and the
/// three marks worth knowing before the first prompt.
pub fn empty_thread(id: &'static str, p: Palette, reduce_motion: bool) -> Div {
    let keys = (0usize..).zip(KEYS).fold(
        typed(div(), empty::KEYS_TEXT)
            .flex()
            .flex_col()
            .gap(px(empty::KEYS_GAP))
            .pt(px(empty::KEYS_TOP))
            .text_color(rgb(p.text_muted)),
        |keys, (i, (state, words))| {
            keys.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(line::GAP))
                    .child(mark((id, i), &p, state, ROW, ROW.side(), reduce_motion))
                    .child(words),
            )
        },
    );
    div()
        .flex()
        .flex_col()
        .items_start()
        .gap(px(empty::GAP))
        .px(px(empty::PAD_X))
        .py(px(empty::PAD_Y))
        .rounded(px(empty::RADIUS))
        .bg(rgb(p.bg))
        .border_1()
        .border_color(rgb(p.border))
        .child(mark(id, &p, State::Idle, HERO, HERO.side(), reduce_motion))
        .child(
            typed(div(), empty::TITLE)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(p.text))
                .child(EMPTY_TITLE),
        )
        .child(
            typed(div(), empty::DESCRIPTION)
                .mt(px(-empty::DESCRIPTION_PULL))
                .text_color(rgb(p.text_muted))
                .child(EMPTY_DESCRIPTION),
        )
        .child(keys)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ring_fills_the_rows_slot_as_the_mark_does() {
        assert!((ch_ui::ring::MD + 2.0 * RING_MARGIN - line::SLOT).abs() < f32::EPSILON);
        assert!(
            (ROW.side() + line::MARK_LEFT + line::MARK_RIGHT - line::SLOT).abs() < f32::EPSILON
        );
    }

    #[test]
    fn the_empty_thread_explains_working_waiting_and_review_in_the_boards_words() {
        let states: Vec<State> = KEYS.iter().map(|(state, _)| *state).collect();
        assert_eq!(states, [State::Working, State::NeedsYou, State::Review]);
        assert_eq!(KEYS[1].1, "Full and amber: it is waiting for you");
        assert_eq!(EMPTY_TITLE, "Describe the task to start");
    }
}
