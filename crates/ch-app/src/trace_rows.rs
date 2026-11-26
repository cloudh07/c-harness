//! The trace: one turn's steps as one run, under a header that reads as the turn's activity line.
//! Folded, the header lays one cell per step beside its words. Open, a tape of small cells runs
//! down from the header's mark through every step and lights the cell on each step's line in the
//! step's tone; it stops at the last step's lit cell, so where it ends is where the turn stands.
//!
//! The header's mark and the tape share one 11 px column, 2 px in and 3 px before the words, the
//! slot every line of the thread keeps, so the tape hangs under the mark's middle column.

use std::sync::Arc;

use ch_ui::Palette;
use ch_ui::cell_row::Row;
use ch_ui::cells::{ROW, State};
use ch_ui::thread::tape::{self, Stretch, Tone};
use ch_ui::thread::{line, thought};
use gpui_kit::base::Button;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    App, ClickEvent, Div, ElementId, InteractiveElement, ParentElement, SharedString, Styled, Svg,
    Window, div, px, rgb,
};

use crate::assets::{Icon, icon};
use crate::cells::{cells, mark};
use crate::session_row::{Held, focus_inset};
use crate::thread_rows::{Elapsed, Out, elapsed_out, ending, row_line, typed, what};

/// The group a header's words and chevron take the hover tone from.
const TRACE_GROUP: &str = "ch-trace";

/// Whether a trace shows its steps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fold {
    /// The steps lie down in the header as a row of cells, one per step.
    Folded(Row),
    /// The steps hang under the header on the tape.
    Open,
}

/// What a click on a header does: opens or folds its trace.
type Toggle = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// A trace's header: the turn's mark, what it is doing or did, and how long it took.
pub struct TraceHeader {
    state: State,
    words: SharedString,
    fold: Fold,
    now: bool,
    out: Option<Elapsed>,
    held: Option<Held>,
    toggle: Option<Toggle>,
}

impl TraceHeader {
    pub fn new(state: State, words: impl Into<SharedString>, fold: Fold) -> Self {
        Self {
            state,
            words: words.into(),
            fold,
            now: false,
            out: None,
            held: None,
            toggle: None,
        }
    }

    /// The turn is in flight or has just stopped, so its words are in the text colour.
    pub fn now(mut self) -> Self {
        self.now = true;
        self
    }

    /// The time at the header's right edge, in figures of equal width.
    pub fn out(self, out: impl Into<SharedString>) -> Self {
        self.elapsed(Elapsed::Fixed(out.into()))
    }

    /// The time at the header's right edge, written out or counting.
    pub fn elapsed(mut self, elapsed: Elapsed) -> Self {
        self.out = Some(elapsed);
        self
    }

    /// What a click, Enter or Space on the header does.
    pub fn on_toggle(
        mut self,
        toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.toggle = Some(Box::new(toggle));
        self
    }

    /// Holds a look still for the gallery. A held header is left out of the Tab order.
    pub fn hold(mut self, held: Held) -> Self {
        self.held = Some(held);
        self
    }

    /// Whether the steps hang under the header.
    pub fn is_open(&self) -> bool {
        self.fold == Fold::Open
    }
}

/// One step under an open header: the sentence it reads as, the file or command that sentence
/// names, how it ended, and the thought it unfolds, if it is a thought.
pub struct TraceStep {
    tone: Tone,
    words: SharedString,
    code: Option<SharedString>,
    out: Option<Out>,
    thought: Option<SharedString>,
}

impl TraceStep {
    /// A step whose lit cell takes `tone`.
    pub fn new(tone: Tone, words: impl Into<SharedString>) -> Self {
        Self {
            tone,
            words: words.into(),
            code: None,
            out: None,
            thought: None,
        }
    }

    /// The file or command the sentence names, in code type after it.
    pub fn code(mut self, code: impl Into<SharedString>) -> Self {
        self.code = Some(code.into());
        self
    }

    /// How the step ended, at the row's right edge.
    pub fn out(mut self, out: Out) -> Self {
        self.out = Some(out);
        self
    }

    /// What the agent thought, unfolded under the step beside the tape.
    pub fn thought(mut self, text: impl Into<SharedString>) -> Self {
        self.thought = Some(text.into());
        self
    }
}

/// A trace: its header, then its steps while the header is open. A folded trace draws no steps;
/// its header's row of cells stands for them.
pub fn trace(
    id: impl Into<ElementId>,
    p: Palette,
    header: TraceHeader,
    steps: Vec<TraceStep>,
    reduce_motion: bool,
) -> Div {
    let id = id.into();
    let open = header.is_open();
    let column =
        div()
            .flex()
            .flex_col()
            .child(header_row(part(&id, "header"), p, header, reduce_motion));
    if !open {
        return column;
    }
    let count = steps.len();
    (0usize..).zip(steps).fold(column, |column, (i, step)| {
        let last = ends_tape(i, count, step.thought.is_some());
        let row = step_row(
            part(&id, format!("step {i}")),
            p,
            &step,
            last,
            reduce_motion,
        );
        column.child(row).children(
            step.thought.map(|text| {
                thought_body(part(&id, format!("thought {i}")), p, text, reduce_motion)
            }),
        )
    })
}

/// An element id under `id`, for one part of a trace or a reply.
pub(crate) fn part(id: &ElementId, name: impl Into<SharedString>) -> ElementId {
    ElementId::NamedChild(Arc::new(id.clone()), name.into())
}

/// Whether step `index` of `count` ends the tape: the last one does, unless a thought unfolds
/// under it, which the tape runs on beside.
fn ends_tape(index: usize, count: usize, has_thought: bool) -> bool {
    index + 1 == count && !has_thought
}

/// The column the header's mark and the tape share, as tall as its row.
fn tape_column() -> Div {
    div()
        .relative()
        .flex_none()
        .ml(px(line::MARK_LEFT))
        .mr(px(line::MARK_RIGHT))
        .w(px(tape::WIDTH))
        .self_stretch()
}

/// The header's words: muted, and in the text colour while the turn is current or the pointer
/// is on the header.
fn header_words_color(p: Palette, now: bool, hovered: bool) -> u32 {
    if now || hovered { p.text } else { p.text_muted }
}

/// What a screen reader hears for a header: its words, then whether it is open.
fn header_label(words: &str, open: bool) -> String {
    let fold = if open { "open" } else { "folded" };
    format!("{words}, {fold}")
}

/// The chevron after a header's words or a thought's step: right while folded, down while open,
/// pulled 2 px in as the board draws it.
fn chevron(open: bool, color: u32) -> Svg {
    let glyph = if open {
        Icon::ChevronDown
    } else {
        Icon::ChevronRight
    };
    icon(glyph, px(line::SLOT), color).ml(px(-line::CHEVRON_PULL))
}

fn header_row(id: ElementId, p: Palette, header: TraceHeader, reduce_motion: bool) -> Button {
    let live = header.held.is_none();
    let hovered = header.held == Some(Held::Hover);
    let open = header.is_open();
    let lead = tape_column()
        .flex()
        .items_center()
        .child(mark(
            part(&id, "mark"),
            &p,
            header.state,
            ROW,
            ROW.side(),
            reduce_motion,
        ))
        .when(open, |lead| {
            lead.child(crate::cells::tape(
                part(&id, "link"),
                &p,
                Stretch::Link,
                reduce_motion,
            ))
        });
    let words = div()
        .min_w_0()
        .truncate()
        .text_color(rgb(header_words_color(p, header.now, hovered)))
        .when(live, |words| {
            words.group_hover(TRACE_GROUP, move |s| s.text_color(rgb(p.text)))
        })
        .child(header.words.clone());
    let strip = match &header.fold {
        Fold::Folded(row) => Some(cells(part(&id, "strip"), &p, row, reduce_motion)),
        Fold::Open => None,
    };
    let glyph = chevron(open, if hovered { p.text } else { p.text_faint }).when(live, |glyph| {
        glyph.group_hover(TRACE_GROUP, move |s| s.text_color(rgb(p.text)))
    });
    let label = header_label(&header.words, open);
    header_button(id, p, header.held)
        .accessibility_label(label)
        .when_some(header.toggle, |row, toggle| row.on_click(toggle))
        .child(lead)
        .child(words)
        .children(strip)
        .child(glyph)
        .children(header.out.map(|out| elapsed_out(p, out).ml_auto()))
}

/// The header's own box: a 28 px row that takes the hover fill under the pointer and the
/// keyboard ring inside its edge, or holds either still.
fn header_button(id: ElementId, p: Palette, held: Option<Held>) -> Button {
    let live = held.is_none();
    typed(Button::new(id), line::TEXT)
        .tab_stop(live)
        .group(TRACE_GROUP)
        .w_full()
        .h(px(line::HEIGHT))
        .flex_none()
        .justify_start()
        .gap(px(line::GAP))
        .px(px(line::PAD_X))
        .rounded(px(line::RADIUS))
        .text_color(rgb(p.text_muted))
        .when(held == Some(Held::Hover), |row| row.bg(rgb(p.hover)))
        .when(live, |row| {
            row.hover(move |s| s.bg(rgb(p.hover)))
                .focus_visible(move |s| s.shadow(focus_inset(p)))
        })
        .when(held == Some(Held::Focus), |row| row.shadow(focus_inset(p)))
}

/// One step's row: its stretch of the tape, its sentence, the chevron of a thought, and how it
/// ended. The row does not clip, so the step's first cell can reach up into the row above.
fn step_row(id: ElementId, p: Palette, step: &TraceStep, last: bool, reduce_motion: bool) -> Div {
    let stretch = Stretch::Step {
        tone: step.tone,
        last,
    };
    row_line(p)
        .h(px(line::HEIGHT))
        .child(tape_column().child(crate::cells::tape(id, &p, stretch, reduce_motion)))
        .child(what(p, step.words.clone(), step.code.clone()))
        .when(step.thought.is_some(), |row| {
            row.child(chevron(true, p.text_faint))
        })
        .children(step.out.clone().map(|out| ending(p, out).ml_auto()))
}

/// A thought unfolded under its step: unlit cells down its whole height beside faint words that
/// wrap to the thread's width.
fn thought_body(id: ElementId, p: Palette, text: SharedString, reduce_motion: bool) -> Div {
    div()
        .flex()
        .items_stretch()
        .gap(px(line::GAP))
        .px(px(line::PAD_X))
        .child(tape_column().child(crate::cells::tape(id, &p, Stretch::Thought, reduce_motion)))
        .child(
            typed(div(), thought::TEXT)
                .flex_1()
                .min_w_0()
                .pb(px(thought::PAD_BOTTOM))
                .text_color(rgb(p.text_faint))
                .child(text),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use ch_ui::{DARK, LIGHT};

    #[test]
    fn the_last_step_ends_the_tape_unless_a_thought_unfolds_under_it() {
        assert!(ends_tape(2, 3, false));
        assert!(!ends_tape(1, 3, false));
        assert!(!ends_tape(2, 3, true));
        assert!(ends_tape(0, 1, false));
    }

    #[test]
    fn the_mark_and_the_tape_share_the_rows_slot() {
        assert!(
            (line::MARK_LEFT + tape::WIDTH + line::MARK_RIGHT - line::SLOT).abs() < f32::EPSILON
        );
        assert!((ROW.side() - tape::WIDTH).abs() < f32::EPSILON);
    }

    #[test]
    fn a_headers_words_are_bright_while_current_or_under_the_pointer() {
        for p in [LIGHT, DARK] {
            assert_eq!(header_words_color(p, false, false), p.text_muted);
            assert_eq!(header_words_color(p, true, false), p.text);
            assert_eq!(header_words_color(p, false, true), p.text);
        }
    }

    #[test]
    fn a_header_tells_a_screen_reader_whether_it_is_open() {
        assert_eq!(
            header_label("Read 4 files, searched twice", false),
            "Read 4 files, searched twice, folded"
        );
        assert_eq!(
            header_label("Running a shell command", true),
            "Running a shell command, open"
        );
    }
}
