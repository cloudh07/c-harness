//! The traces page: one turn's steps as one run under a header. Live, open and folded; settled,
//! folded and open with a thought unfolded; waiting on the person; failed, open and folded; the
//! header held under the pointer and under the keyboard; and the one trace today's data fills.

use ch_ui::Palette;
use ch_ui::cell_row::{Step, strip};
use ch_ui::cells::State;
use ch_ui::thread::tape::Tone;
use gpui_kit::{Div, IntoElement, ParentElement, Stateful, Styled, div, px};

use super::{core_figure, figure, side, specs};
use crate::session_row::Held;
use crate::thread_rows::Out;
use crate::trace_rows::{Fold, TraceHeader, TraceStep, trace};
use crate::view_model::{Action, trace_summary};
use crate::widgets::eyebrow;

/// The board's three specimen widths for a trace.
const NARROW: f32 = 360.0;
const MIDDLE: f32 = 440.0;
const WIDE: f32 = 520.0;
/// The file and the command the target sentences name.
const FILE: &str = "restore.rs";
const COMMAND: &str = "cargo test -p ch-app restore";
/// What the settled trace's Thought step unfolds.
const THOUGHT: &str = "The failure only shows on Windows, where a rename can lag behind the \
                       write. If restore reads the manifest first, it sees the old one. Waiting \
                       on the writer's handle would close the gap.";
/// The settled folded trace: four reads and two searches.
const SETTLED: [Action; 6] = [
    Action::Read,
    Action::Read,
    Action::Read,
    Action::Read,
    Action::Search,
    Action::Search,
];
/// The calls under the settled open trace's thought.
const THOUGHT_TURN: [Action; 3] = [Action::Read, Action::Read, Action::Search];
/// The calls in the trace today's data can fill.
const TODAY: [Action; 3] = [Action::Read, Action::Edit, Action::Shell];

/// One of the board's trace specimens.
struct Specimen {
    caption: &'static str,
    width: f32,
    header: TraceHeader,
    steps: Vec<TraceStep>,
    /// The steps name a file or a command, which the core does not report yet.
    waits_for_core: bool,
}

impl Specimen {
    fn new(caption: &'static str, width: f32, header: TraceHeader) -> Self {
        Self {
            caption,
            width,
            header,
            steps: Vec::new(),
            waits_for_core: false,
        }
    }

    fn steps(mut self, steps: impl IntoIterator<Item = TraceStep>) -> Self {
        self.steps = steps.into_iter().collect();
        self
    }

    fn waits_for_core(mut self) -> Self {
        self.waits_for_core = true;
        self
    }
}

/// A done step that read `file`.
fn read(file: &'static str) -> TraceStep {
    TraceStep::new(Tone::Muted, "Read").code(file)
}

/// A done step that searched the files for a word.
fn searched() -> TraceStep {
    TraceStep::new(Tone::Muted, "Searched for").code("settled")
}

/// A done step that edited the file, with the lines it added and removed.
fn edited() -> TraceStep {
    TraceStep::new(Tone::Muted, "Edited")
        .code(FILE)
        .out(Out::Diff {
            added: 12,
            removed: 4,
        })
}

/// The live turn's header, folded or open.
fn running(fold: Fold) -> TraceHeader {
    TraceHeader::new(State::Working, Action::Shell.doing(), fold)
        .now()
        .out("0:41")
}

/// The failed turn's header, folded or open.
fn stopped(fold: Fold) -> TraceHeader {
    TraceHeader::new(State::Failed, "Stopped at a failed command", fold)
        .now()
        .out("44s")
}

/// The settled turn's header, folded: one cell per call.
fn settled() -> TraceHeader {
    let row = strip(&SETTLED.map(|_| Step::Done));
    TraceHeader::new(State::Landed, trace_summary(&SETTLED), Fold::Folded(row)).out("18s")
}

/// The board's ten traces in its order.
fn specimens() -> Vec<Specimen> {
    vec![
        Specimen::new(
            "Live and open: the lit cell of the running step blinks. Sentences that name a file \
             or a command",
            MIDDLE,
            running(Fold::Open),
        )
        .steps([
            read(FILE),
            searched(),
            edited(),
            TraceStep::new(Tone::Live, "Running")
                .code(COMMAND)
                .out(Out::Text("0:12".into())),
        ])
        .waits_for_core(),
        Specimen::new(
            "Live and folded: the last cell is the step that is running",
            NARROW,
            running(Fold::Folded(strip(&[
                Step::Done,
                Step::Done,
                Step::Done,
                Step::Running,
            ]))),
        ),
        Specimen::new(
            "Settled and folded: one cell per step lies down in the header",
            NARROW,
            settled(),
        ),
        Specimen::new(
            "Settled and open, with the Thought step unfolded",
            WIDE,
            TraceHeader::new(State::Landed, trace_summary(&THOUGHT_TURN), Fold::Open).out("21s"),
        )
        .steps([
            TraceStep::new(Tone::Muted, "Thought for 8s").thought(THOUGHT),
            read(FILE),
            read("writer.rs"),
            searched(),
        ])
        .waits_for_core(),
        Specimen::new(
            "Needs you: the last cell is amber. In the frame the approval card stands in for \
             this step",
            MIDDLE,
            TraceHeader::new(State::NeedsYou, "Waiting for your answer", Fold::Open)
                .now()
                .out("0:08"),
        )
        .steps([
            edited(),
            TraceStep::new(Tone::Hot, "Wants to run a shell command"),
        ]),
        Specimen::new(
            "A failed step: its cell and its result are red",
            MIDDLE,
            stopped(Fold::Open),
        )
        .steps([
            read(FILE),
            edited(),
            TraceStep::new(Tone::Bad, "Ran")
                .code(COMMAND)
                .out(Out::Failed {
                    words: "2 failed".into(),
                    tail: Some("· 31s".into()),
                }),
        ]),
        Specimen::new(
            "Folded, the failed step stays red",
            NARROW,
            stopped(Fold::Folded(strip(&[Step::Done, Step::Done, Step::Failed]))),
        ),
        Specimen::new("Header, hover", NARROW, settled().hold(Held::Hover)),
        Specimen::new(
            "Header, keyboard focus",
            NARROW,
            settled().hold(Held::Focus),
        ),
        Specimen::new(
            "Open, with today's data: a call's name and whether it passed",
            NARROW,
            TraceHeader::new(State::Landed, trace_summary(&TODAY), Fold::Open),
        )
        .steps(
            TODAY
                .iter()
                .map(|action| TraceStep::new(Tone::Muted, action.done())),
        ),
    ]
}

pub(super) fn column(id: &'static str, p: Palette, reduce_motion: bool) -> Stateful<Div> {
    side(id, p)
        .child(eyebrow(p, "Trace"))
        .child(traces(p, reduce_motion))
}

/// A box `width` px wide that stretches the trace across, as the thread's column does.
fn wide(width: f32, body: impl IntoElement) -> Div {
    div().w(px(width)).flex().flex_col().child(body)
}

fn traces(p: Palette, reduce_motion: bool) -> Div {
    (0usize..)
        .zip(specimens())
        .fold(specs(), |line, (i, specimen)| {
            let body = wide(
                specimen.width,
                trace(
                    ("trace", i),
                    p,
                    specimen.header,
                    specimen.steps,
                    reduce_motion,
                ),
            );
            if specimen.waits_for_core {
                line.child(core_figure(p, body, specimen.caption))
            } else {
                line.child(figure(p, body, specimen.caption))
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_traces_are_the_boards_ten_in_its_order() {
        let captions: Vec<&str> = specimens().iter().map(|s| s.caption).collect();
        assert_eq!(
            captions,
            [
                "Live and open: the lit cell of the running step blinks. Sentences that name a \
                 file or a command",
                "Live and folded: the last cell is the step that is running",
                "Settled and folded: one cell per step lies down in the header",
                "Settled and open, with the Thought step unfolded",
                "Needs you: the last cell is amber. In the frame the approval card stands in \
                 for this step",
                "A failed step: its cell and its result are red",
                "Folded, the failed step stays red",
                "Header, hover",
                "Header, keyboard focus",
                "Open, with today's data: a call's name and whether it passed",
            ]
        );
    }

    #[test]
    fn only_the_boards_two_marked_traces_wait_for_the_core() {
        let waiting: Vec<bool> = specimens().iter().map(|s| s.waits_for_core).collect();
        assert_eq!(
            waiting,
            [
                true, false, false, true, false, false, false, false, false, false
            ]
        );
    }

    #[test]
    fn a_folded_trace_carries_no_steps_and_an_open_one_does() {
        for specimen in specimens() {
            assert_eq!(
                specimen.header.is_open(),
                !specimen.steps.is_empty(),
                "{}",
                specimen.caption
            );
        }
    }

    #[test]
    fn settled_headers_read_as_the_summary_of_their_calls() {
        assert_eq!(trace_summary(&SETTLED), "Read 4 files, searched twice");
        assert_eq!(trace_summary(&THOUGHT_TURN), "Read 2 files, searched once");
        assert_eq!(trace_summary(&TODAY), "3 tool calls");
    }

    #[test]
    fn todays_steps_use_the_tool_words() {
        assert_eq!(
            TODAY.map(Action::done),
            ["Read a file", "Edited a file", "Ran a shell command"]
        );
    }

    #[test]
    fn the_settled_strip_has_one_cell_per_call() {
        assert_eq!(
            strip(&SETTLED.map(|_| Step::Done)).cells.len(),
            SETTLED.len()
        );
    }
}
