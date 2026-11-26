//! Where a turn's tool calls sit in its reply, and what their traces read as.
//!
//! The core notes how much of the reply had arrived when each call started, so the thread cuts
//! the reply there: the text before, the calls as one trace, the text after. Calls with no text
//! between them share a trace. A trace's header reads as what its calls did, or, while the turn
//! is on it, as the turn's activity line.

use std::collections::HashMap;

use ch_core::{ToolCall, ToolStatus};
use ch_ui::cell_row::Step;
use ch_ui::cells::State;
use ch_ui::thread::tape::Tone;
use gpui_kit::SharedString;

use super::answers::Settled;
use crate::view_model::{Action, trace_summary};

/// The most steps one open trace lists, and the most cells its folded strip lays down. A longer
/// trace shows its last steps under a line that counts the rest.
pub(super) const SHOWN_STEPS: usize = 30;

/// One stretch of a turn: text the agent wrote, calls it ran with no text between them, or the
/// line an approval left once it stopped waiting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Piece<'a> {
    Text(&'a str),
    Trace(&'a [ToolCall]),
    Settled(&'a Settled),
}

/// `reply` cut where `calls` started and where `lines` settled, in the order those happened.
/// Text that is only space is left out, so calls on either side of it share a trace; a line
/// splits them as text does. A call or line placed past the end of the reply, as one can be
/// after a retry cut the reply back, sits at its end.
pub(super) fn pieces<'a>(
    reply: &'a str,
    calls: &'a [ToolCall],
    lines: &'a [Settled],
) -> Vec<Piece<'a>> {
    let mut cutter = Cutter {
        reply,
        calls,
        out: Vec::new(),
        cut: 0,
        run: 0,
    };
    let mut lines = lines.iter().peekable();
    for (i, call) in calls.iter().enumerate() {
        while let Some(line) = lines.next_if(|line| line.spot.calls <= i) {
            cutter.line(i, line);
        }
        cutter.call(i, call.reply_at);
    }
    for line in lines {
        cutter.line(calls.len(), line);
    }
    cutter.finish()
}

/// Cuts a reply into pieces from its start to its end.
struct Cutter<'a> {
    reply: &'a str,
    calls: &'a [ToolCall],
    out: Vec<Piece<'a>>,
    /// How far into the reply the pieces so far reach.
    cut: usize,
    /// The first call not in a trace yet.
    run: usize,
}

impl<'a> Cutter<'a> {
    /// The reply from the cut to `at`, if it is more than space. The cut moves to `at`, or
    /// stays where it is when `at` falls before it.
    fn text(&mut self, at: usize) -> Option<&'a str> {
        let reply = self.reply;
        let at = floor_boundary(reply, at).max(self.cut);
        let text = &reply[self.cut..at];
        self.cut = at;
        (!text.trim().is_empty()).then_some(text)
    }

    /// Puts the calls before call `i` that are not in a trace yet into one.
    fn trace(&mut self, i: usize) {
        let calls = self.calls;
        if self.run < i {
            self.out.push(Piece::Trace(&calls[self.run..i]));
        }
        self.run = i;
    }

    /// Call `i`, which started `at` bytes into the reply.
    fn call(&mut self, i: usize, at: usize) {
        if let Some(text) = self.text(at) {
            self.trace(i);
            self.out.push(Piece::Text(text));
        }
    }

    /// A line that settled before call `i` started.
    fn line(&mut self, i: usize, line: &'a Settled) {
        let text = self.text(line.spot.reply_at);
        self.trace(i);
        self.out.extend(text.map(Piece::Text));
        self.out.push(Piece::Settled(line));
    }

    fn finish(mut self) -> Vec<Piece<'a>> {
        self.trace(self.calls.len());
        let rest = &self.reply[self.cut..];
        if !rest.trim().is_empty() {
            self.out.push(Piece::Text(rest));
        }
        self.out
    }
}

/// The nearest place at or before `at` that falls between two characters of `text`.
fn floor_boundary(text: &str, at: usize) -> usize {
    (0..=at.min(text.len()))
        .rev()
        .find(|&i| text.is_char_boundary(i))
        .unwrap_or(0)
}

/// One step under an open trace: the tone its cell lights in, its sentence, and whether it
/// failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct StepLook {
    pub tone: Tone,
    pub words: SharedString,
    pub failed: bool,
}

impl StepLook {
    fn new(tone: Tone, words: impl Into<SharedString>) -> Self {
        Self {
            tone,
            words: words.into(),
            failed: false,
        }
    }
}

/// A trace's steps, as rows under its open header and as cells in its folded strip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Steps {
    pub rows: Vec<StepLook>,
    pub strip: Vec<Step>,
}

/// The steps of a trace that ran `calls`. On the trace the turn is on `now`, a call still
/// running is the live step, and a call waiting for the person to approve `approval`, a tool's
/// name, is the hot one: the running call when it is that tool, or a step after the rest. On
/// any other trace a call still running was stopped, so it reads as what was tried.
pub(super) fn steps(calls: &[ToolCall], now: bool, approval: Option<&str>) -> Steps {
    let mut all: Vec<(StepLook, Step)> = calls.iter().map(|call| step(call, now)).collect();
    if let Some(tool) = approval.filter(|_| now) {
        let wants = (
            StepLook::new(Tone::Hot, Action::of(tool).wants()),
            Step::Waiting,
        );
        let waits_on_last = calls
            .last()
            .is_some_and(|call| call.status == ToolStatus::Running && call.name == tool);
        if waits_on_last {
            all.pop();
        }
        all.push(wants);
    }
    let earlier = all.len().saturating_sub(SHOWN_STEPS);
    let shown = all.split_off(earlier);
    let strip = shown.iter().map(|&(_, cell)| cell).collect();
    let rows = (earlier > 0)
        .then(|| StepLook::new(Tone::Muted, earlier_steps(earlier)))
        .into_iter()
        .chain(shown.into_iter().map(|(row, _)| row))
        .collect();
    Steps { rows, strip }
}

/// One call as a step and as a cell.
fn step(call: &ToolCall, now: bool) -> (StepLook, Step) {
    let action = Action::of(&call.name);
    match call.status {
        ToolStatus::Running if now => (StepLook::new(Tone::Live, action.doing()), Step::Running),
        ToolStatus::Running => (StepLook::new(Tone::Muted, action.tried()), Step::Done),
        ToolStatus::Succeeded => (StepLook::new(Tone::Muted, action.done()), Step::Done),
        ToolStatus::Failed => (
            StepLook {
                failed: true,
                ..StepLook::new(Tone::Bad, action.tried())
            },
            Step::Failed,
        ),
    }
}

/// The line over a trace's last steps that counts the steps left out.
fn earlier_steps(count: usize) -> String {
    if count == 1 {
        "1 earlier step".to_owned()
    } else {
        format!("{count} earlier steps")
    }
}

/// The header of a trace the turn is through with: what its calls did, counted, or, on the
/// `last` thing its turn did, the failed call it stopped at.
pub(super) fn settled_header(calls: &[ToolCall], last: bool) -> (State, String) {
    match calls.last() {
        Some(call) if last && call.status == ToolStatus::Failed => (
            State::Failed,
            Action::of(&call.name).stopped_at().to_owned(),
        ),
        _ => {
            let actions: Vec<Action> = calls.iter().map(|call| Action::of(&call.name)).collect();
            (State::Landed, trace_summary(&actions))
        }
    }
}

/// Where turn `index` of `turns` sits in a list of `kept` entries lined up with the last of the
/// turns, if it has one.
pub(super) fn lined_up(kept: usize, index: usize, turns: usize) -> Option<usize> {
    turns
        .checked_sub(index)
        .and_then(|back| kept.checked_sub(back))
}

/// The traces of the turns on screen: the calls of each finished turn, and which traces the
/// person opened or folded.
#[derive(Debug, Default)]
pub(super) struct Traces {
    /// The calls of each finished turn, in order and lined up with the last of the turns. Turns
    /// read back from omp come before any of these and have none.
    past: Vec<Vec<ToolCall>>,
    /// Whether the trace keyed by its first call, or by the approval it waits on, is open, for
    /// each trace the person opened or folded.
    folds: HashMap<String, bool>,
}

impl Traces {
    /// Keeps the calls of a turn that has just finished.
    pub(super) fn finish_turn(&mut self, calls: Vec<ToolCall>) {
        self.past.push(calls);
    }

    /// Drops every finished turn's calls, when the turns they lined up with are replaced.
    pub(super) fn forget_turns(&mut self) {
        self.past.clear();
    }

    /// The calls of turn `index` of `turns` finished turns.
    pub(super) fn past(&self, index: usize, turns: usize) -> &[ToolCall] {
        lined_up(self.past.len(), index, turns)
            .and_then(|at| self.past.get(at))
            .map_or(&[], Vec::as_slice)
    }

    /// Whether the trace keyed `key` is open: as the person left it, or else `default`.
    pub(super) fn is_open(&self, key: &str, default: bool) -> bool {
        self.folds.get(key).copied().unwrap_or(default)
    }

    /// Opens the trace keyed `key` if it is folded, or folds it if it is open.
    pub(super) fn toggle(&mut self, key: &str, default: bool) {
        let open = self.is_open(key, default);
        self.folds.insert(key.to_owned(), !open);
    }
}

#[cfg(test)]
mod tests {
    use ch_core::ApprovalDecision;

    use super::super::answers::{How, Spot};
    use super::*;

    fn call(id: &str, name: &str, status: ToolStatus, reply_at: usize) -> ToolCall {
        ToolCall {
            id: id.into(),
            name: name.into(),
            status,
            reply_at,
        }
    }

    fn done(id: &str, reply_at: usize) -> ToolCall {
        call(id, "read", ToolStatus::Succeeded, reply_at)
    }

    #[test]
    fn a_reply_is_cut_where_its_calls_ran() {
        let reply = "I'll read the file. The writer settles late.";
        let at = "I'll read the file.".len();
        let calls = [done("t1", at), done("t2", at)];
        assert_eq!(
            pieces(reply, &calls, &[]),
            [
                Piece::Text("I'll read the file."),
                Piece::Trace(&calls),
                Piece::Text(" The writer settles late."),
            ]
        );
    }

    #[test]
    fn calls_with_only_space_between_them_share_a_trace() {
        let reply = "Looking.\n\n  \nFound it.";
        let calls = [done("t1", 8), done("t2", 11), done("t3", 13)];
        assert_eq!(
            pieces(reply, &calls, &[]),
            [
                Piece::Text("Looking."),
                Piece::Trace(&calls),
                Piece::Text("Found it."),
            ]
        );
    }

    #[test]
    fn text_between_calls_splits_them_into_two_traces() {
        let reply = "First.Second.";
        let calls = [done("t1", 0), done("t2", 6), done("t3", 13)];
        assert_eq!(
            pieces(reply, &calls, &[]),
            [
                Piece::Trace(&calls[..1]),
                Piece::Text("First."),
                Piece::Trace(&calls[1..2]),
                Piece::Text("Second."),
                Piece::Trace(&calls[2..]),
            ]
        );
    }

    #[test]
    fn a_turn_with_nothing_has_no_pieces_and_one_without_calls_is_all_text() {
        assert_eq!(pieces("", &[], &[]), []);
        assert_eq!(pieces("  \n", &[], &[]), []);
        assert_eq!(pieces("Done.", &[], &[]), [Piece::Text("Done.")]);
        let calls = [done("t1", 0)];
        assert_eq!(pieces("", &calls, &[]), [Piece::Trace(&calls)]);
    }

    fn line(reply_at: usize, calls: usize, decision: ApprovalDecision) -> Settled {
        Settled {
            spot: Spot { reply_at, calls },
            how: How::Answered {
                decision,
                at: "14:02".to_owned(),
            },
        }
    }

    fn withdrawn(reply_at: usize, calls: usize) -> Settled {
        Settled {
            spot: Spot { reply_at, calls },
            how: How::Withdrawn,
        }
    }

    #[test]
    fn an_approved_call_runs_after_the_line_its_answer_left() {
        let reply = "I'll run the tests. They pass.";
        let at = "I'll run the tests.".len();
        let calls = [call("t1", "bash", ToolStatus::Succeeded, at)];
        let lines = [line(at, 0, ApprovalDecision::ApproveOnce)];
        assert_eq!(
            pieces(reply, &calls, &lines),
            [
                Piece::Text("I'll run the tests."),
                Piece::Settled(&lines[0]),
                Piece::Trace(&calls),
                Piece::Text(" They pass."),
            ]
        );
    }

    #[test]
    fn a_denied_request_leaves_its_line_between_the_text_around_it() {
        let reply = "I'll delete the build. Leaving it, then.";
        let at = "I'll delete the build.".len();
        let lines = [line(at, 0, ApprovalDecision::Deny)];
        assert_eq!(
            pieces(reply, &[], &lines),
            [
                Piece::Text("I'll delete the build."),
                Piece::Settled(&lines[0]),
                Piece::Text(" Leaving it, then."),
            ]
        );
    }

    #[test]
    fn a_line_splits_calls_that_would_share_a_trace() {
        let reply = "Checking.Found it.";
        let calls = [done("t1", 9), done("t2", 9)];
        let lines = [withdrawn(9, 1)];
        assert_eq!(
            pieces(reply, &calls, &lines),
            [
                Piece::Text("Checking."),
                Piece::Trace(&calls[..1]),
                Piece::Settled(&lines[0]),
                Piece::Trace(&calls[1..]),
                Piece::Text("Found it."),
            ]
        );
    }

    #[test]
    fn lines_at_one_spot_keep_the_order_they_settled_in() {
        let lines = [line(5, 0, ApprovalDecision::ApproveOnce), withdrawn(5, 0)];
        assert_eq!(
            pieces("Ready.", &[], &lines),
            [
                Piece::Text("Ready"),
                Piece::Settled(&lines[0]),
                Piece::Settled(&lines[1]),
                Piece::Text("."),
            ]
        );
    }

    #[test]
    fn a_line_keeps_its_place_as_the_reply_grows() {
        let lines = [line(7, 0, ApprovalDecision::ApproveForSession)];
        let before = pieces("Before.", &[], &lines);
        let after = pieces("Before. And then some more.", &[], &lines);
        assert_eq!(before, [Piece::Text("Before."), Piece::Settled(&lines[0])]);
        assert_eq!(after[..2], before[..]);
        assert_eq!(after[2..], [Piece::Text(" And then some more.")]);
    }

    #[test]
    fn a_line_past_the_end_of_a_cut_back_reply_sits_at_its_end() {
        let reply = "Retrying.";
        let calls = [done("t1", 4)];
        let lines = [withdrawn(400, 1)];
        assert_eq!(
            pieces(reply, &calls, &lines),
            [
                Piece::Text("Retr"),
                Piece::Trace(&calls),
                Piece::Text("ying."),
                Piece::Settled(&lines[0]),
            ]
        );
    }

    #[test]
    fn a_call_past_the_end_of_a_cut_back_reply_sits_at_its_end() {
        // A retry cut the reply back below where the second call started.
        let reply = "Retrying.";
        let calls = [done("t1", 4), done("t2", 400)];
        assert_eq!(
            pieces(reply, &calls, &[]),
            [
                Piece::Text("Retr"),
                Piece::Trace(&calls[..1]),
                Piece::Text("ying."),
                Piece::Trace(&calls[1..]),
            ]
        );
    }

    #[test]
    fn a_cut_never_splits_a_character() {
        let reply = "Việt Nam";
        // "ệ" takes bytes 2 to 4, so a cut at byte 3 or 4 moves back to before it.
        let calls = [done("t1", 3)];
        assert_eq!(
            pieces(reply, &calls, &[]),
            [
                Piece::Text("Vi"),
                Piece::Trace(&calls),
                Piece::Text("ệt Nam"),
            ]
        );
        let lines = [withdrawn(4, 0)];
        assert_eq!(
            pieces(reply, &[], &lines),
            [
                Piece::Text("Vi"),
                Piece::Settled(&lines[0]),
                Piece::Text("ệt Nam"),
            ]
        );
        assert_eq!(floor_boundary(reply, 3), 2);
        assert_eq!(floor_boundary(reply, 99), reply.len());
        assert_eq!(floor_boundary("", 5), 0);
    }

    #[test]
    fn calls_that_started_out_of_order_never_run_the_cut_backwards() {
        let reply = "One. Two.";
        let calls = [done("t1", 5), done("t2", 2)];
        assert_eq!(
            pieces(reply, &calls, &[]),
            [
                Piece::Text("One. "),
                Piece::Trace(&calls),
                Piece::Text("Two."),
            ]
        );
    }

    fn words(steps: &Steps) -> Vec<&str> {
        steps.rows.iter().map(|row| row.words.as_ref()).collect()
    }

    #[test]
    fn each_call_reads_as_it_ended() {
        let calls = [
            call("t1", "read", ToolStatus::Succeeded, 0),
            call("t2", "bash", ToolStatus::Failed, 0),
            call("t3", "edit", ToolStatus::Running, 0),
        ];
        let now = steps(&calls, true, None);
        assert_eq!(
            words(&now),
            ["Read a file", "Run a shell command", "Editing a file"]
        );
        assert_eq!(
            now.rows.iter().map(|row| row.tone).collect::<Vec<_>>(),
            [Tone::Muted, Tone::Bad, Tone::Live]
        );
        assert_eq!(
            now.rows.iter().map(|row| row.failed).collect::<Vec<_>>(),
            [false, true, false]
        );
        assert_eq!(now.strip, [Step::Done, Step::Failed, Step::Running]);
    }

    #[test]
    fn a_call_still_running_on_a_settled_trace_was_stopped() {
        let calls = [call("t1", "bash", ToolStatus::Running, 0)];
        let settled = steps(&calls, false, None);
        assert_eq!(words(&settled), ["Run a shell command"]);
        assert_eq!(settled.rows[0].tone, Tone::Muted);
        assert_eq!(settled.strip, [Step::Done]);
    }

    #[test]
    fn a_running_call_waiting_on_the_person_becomes_the_hot_step() {
        let calls = [
            call("t1", "read", ToolStatus::Succeeded, 0),
            call("t2", "bash", ToolStatus::Running, 0),
        ];
        let waiting = steps(&calls, true, Some("bash"));
        assert_eq!(
            words(&waiting),
            ["Read a file", "Wants to run a shell command"]
        );
        assert_eq!(waiting.rows[1].tone, Tone::Hot);
        assert_eq!(waiting.strip, [Step::Done, Step::Waiting]);
    }

    #[test]
    fn an_approval_for_a_call_not_started_yet_follows_the_rest() {
        let calls = [call("t1", "read", ToolStatus::Running, 0)];
        let waiting = steps(&calls, true, Some("edit"));
        assert_eq!(words(&waiting), ["Reading a file", "Wants to edit a file"]);
        assert_eq!(waiting.strip, [Step::Running, Step::Waiting]);
        let alone = steps(&[], true, Some("bash"));
        assert_eq!(words(&alone), ["Wants to run a shell command"]);
        assert_eq!(alone.strip, [Step::Waiting]);
    }

    #[test]
    fn only_the_trace_the_turn_is_on_waits_on_the_person() {
        let calls = [call("t1", "bash", ToolStatus::Running, 0)];
        assert_eq!(
            steps(&calls, false, Some("bash")),
            steps(&calls, false, None)
        );
    }

    #[test]
    fn a_long_trace_shows_its_last_steps_under_a_count_of_the_rest() {
        let calls: Vec<ToolCall> = (0..35).map(|i| done(&format!("t{i}"), 0)).collect();
        let long = steps(&calls, false, None);
        assert_eq!(long.rows.len(), SHOWN_STEPS + 1);
        assert_eq!(long.rows[0].words.as_ref(), "5 earlier steps");
        assert_eq!(long.rows[0].tone, Tone::Muted);
        assert_eq!(long.strip.len(), SHOWN_STEPS);
        let one_over: Vec<ToolCall> = (0..31).map(|i| done(&format!("t{i}"), 0)).collect();
        assert_eq!(
            steps(&one_over, false, None).rows[0].words.as_ref(),
            "1 earlier step"
        );
        let exact: Vec<ToolCall> = (0..30).map(|i| done(&format!("t{i}"), 0)).collect();
        assert_eq!(steps(&exact, false, None).rows.len(), SHOWN_STEPS);
    }

    #[test]
    fn a_settled_header_counts_what_the_calls_did() {
        let calls = [
            call("t1", "read", ToolStatus::Succeeded, 0),
            call("t2", "read", ToolStatus::Succeeded, 0),
            call("t3", "grep", ToolStatus::Succeeded, 0),
        ];
        assert_eq!(
            settled_header(&calls, true),
            (State::Landed, "Read 2 files, searched once".to_owned())
        );
    }

    #[test]
    fn a_turn_that_ended_on_a_failed_call_says_it_stopped_there() {
        let calls = [
            call("t1", "read", ToolStatus::Succeeded, 0),
            call("t2", "bash", ToolStatus::Failed, 0),
        ];
        assert_eq!(
            settled_header(&calls, true),
            (State::Failed, "Stopped at a failed command".to_owned())
        );
        // The turn went on after it, so the failure is one step among the rest.
        assert_eq!(
            settled_header(&calls, false),
            (State::Landed, "Read a file, ran a shell command".to_owned())
        );
    }

    #[test]
    fn finished_turns_line_up_with_the_last_of_the_turns() {
        let mut traces = Traces::default();
        traces.finish_turn(vec![done("a", 0)]);
        traces.finish_turn(Vec::new());
        traces.finish_turn(vec![done("c", 0)]);
        // Five turns on screen: two read back from omp, then the three finished here.
        assert_eq!(traces.past(0, 5), []);
        assert_eq!(traces.past(1, 5), []);
        assert_eq!(traces.past(2, 5)[0].id, "a");
        assert_eq!(traces.past(3, 5), []);
        assert_eq!(traces.past(4, 5)[0].id, "c");
        assert_eq!(traces.past(5, 5), []);
        traces.forget_turns();
        assert_eq!(traces.past(4, 5), []);
    }

    #[test]
    fn a_trace_stays_as_the_person_left_it() {
        let mut traces = Traces::default();
        assert!(traces.is_open("t1", true));
        assert!(!traces.is_open("t1", false));
        traces.toggle("t1", true);
        assert!(!traces.is_open("t1", true));
        // Folded by the person, it stays folded once its turn moves on.
        assert!(!traces.is_open("t1", false));
        traces.toggle("t1", false);
        assert!(traces.is_open("t1", false));
    }
}
