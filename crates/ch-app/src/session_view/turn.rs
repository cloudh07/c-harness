//! One turn in the thread: the prompt, then the reply cut where the agent ran its tools, each
//! run a trace between the stretches of text, then the line that says how the turn ended.
//!
//! While the turn is on a trace, that trace's header is the turn's activity line, so no other
//! line follows it. Once the turn moves on, the trace folds to a row of cells unless the person
//! opened it. A request the turn waits on is a card at the end of the reply; once answered or
//! taken back, a line takes its place where the reply had got to.

use ch_core::{ApprovalRequest, ToolCall};
use ch_ui::Palette;
use ch_ui::cell_row::strip;
use ch_ui::cells::State;
use ch_ui::thread::column as thread_column;
use gpui_kit::{ClickEvent, Context, Div, ElementId, ParentElement, SharedString, Styled, div, px};

use super::answers::{self, Settled};
use super::marks::Marker;
use super::trace::{Piece, StepLook, Steps, Traces, pieces, settled_header, steps};
use super::{Phase, SessionView};
use crate::approval_card::approval_card;
use crate::reply_rows::{Above, Doing, End, prompt_bubble, reply_body, reply_column, reply_end};
use crate::thread_rows::{Elapsed, Out, checkpoint_marker, restore_button, restoring_marker};
use crate::trace_rows::{Fold, TraceHeader, TraceStep, part, trace};
use crate::widgets::muted;

/// The words at the right edge of a step whose call failed.
const FAILED_STEP: &str = "Failed";
/// The line in place of a turn that settled with nothing to show.
const NO_REPLY: &str = "No reply.";

/// What one turn shows.
pub(super) struct Turn<'a> {
    /// The key every element of the turn is named under.
    pub id: &'a str,
    /// Empty for a turn read back from omp with no prompt, e.g. after compaction.
    pub prompt: &'a str,
    pub reply: &'a str,
    /// The most characters of one stretch of the reply that are drawn. A longer stretch shows
    /// its end. The current turn gets more while the person reads, so a start they are looking
    /// at stays on screen as the reply grows.
    pub room: usize,
    /// The tool calls the turn ran, in order.
    pub calls: &'a [ToolCall],
    /// How the reply ended, or `None` when the turn settled with no text.
    pub end: Option<End>,
    /// The requests waiting on the person, each drawn as a card at the end of the reply. The
    /// first is the one the turn is held on while it is going.
    pub approvals: &'a [ApprovalRequest],
    /// The questions waiting on the person, each drawn as a card after the approvals.
    pub questions: Vec<Div>,
    /// The lines of the turn's requests that stopped waiting, in the order they did.
    pub settled: &'a [Settled],
    /// The turn under way or just ended, rather than one the thread has moved past.
    pub current: bool,
    /// The checkpoint above the prompt, which puts the tree back to before it.
    pub marker: Option<Marker>,
}

/// What a trace is to its turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Role<'a> {
    /// The turn is on it: its header is the activity line.
    Now(&'a Doing),
    /// The last thing a turn that has ended did.
    Last,
    /// The turn went on after it.
    Earlier,
}

/// What piece `index` of `count` is to a turn going as `doing` says, or ended when `None`.
fn role(index: usize, count: usize, doing: Option<&Doing>) -> Role<'_> {
    if index + 1 < count {
        Role::Earlier
    } else {
        doing.map_or(Role::Last, Role::Now)
    }
}

/// How a trace reads.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Look {
    state: State,
    words: SharedString,
    elapsed: Option<Elapsed>,
    /// Its words take the text colour: the turn is on it, or has just stopped at it.
    now: bool,
    /// Open unless the person folded it.
    open: bool,
    steps: Steps,
}

/// How a trace that ran `calls` reads as `role` in its turn. `approval` is the tool the turn
/// waits on the person to approve, and `current` is whether the turn is the one under way.
fn look(calls: &[ToolCall], role: Role<'_>, approval: Option<&str>, current: bool) -> Look {
    match role {
        Role::Now(doing) => Look {
            state: doing.state,
            words: doing.words.clone(),
            elapsed: doing.elapsed.clone(),
            now: true,
            open: true,
            steps: steps(calls, true, approval),
        },
        Role::Last | Role::Earlier => {
            let (state, words) = settled_header(calls, role == Role::Last);
            Look {
                state,
                words: words.into(),
                elapsed: None,
                now: current && state == State::Failed,
                open: false,
                steps: steps(calls, false, None),
            }
        }
    }
}

/// The turn's pieces, with an empty trace at the end for a request the turn waits on when the
/// agent has not run anything since its last text or line, so the request has a step to light.
fn cut<'a>(
    reply: &'a str,
    calls: &'a [ToolCall],
    lines: &'a [Settled],
    waiting: bool,
) -> Vec<Piece<'a>> {
    let mut out = pieces(reply, calls, lines);
    if waiting && !matches!(out.last(), Some(Piece::Trace(_))) {
        out.push(Piece::Trace(&[]));
    }
    out
}

/// Whether the line under the reply is drawn. A turn on a trace has its activity line in the
/// trace's header, and a finished reply with no text has nothing to copy.
fn draws_end(end: &End, ends_on_trace: bool, reply: &str) -> bool {
    match end {
        End::Going(_) => !ends_on_trace,
        End::Complete { .. } => !reply.trim().is_empty(),
        End::Stopped | End::Failed => true,
    }
}

/// What a trace's open or folded state is kept under: its first call, or the request it waits
/// on before any call started, or else its place in the turn.
fn fold_key(calls: &[ToolCall], approval: Option<&ApprovalRequest>, place: &ElementId) -> String {
    calls
        .first()
        .map(|call| call.id.clone())
        .or_else(|| approval.map(|request| request.id().to_owned()))
        .unwrap_or_else(|| place.to_string())
}

/// A step under an open trace.
fn trace_step(look: StepLook) -> TraceStep {
    let step = TraceStep::new(look.tone, look.words);
    if look.failed {
        step.out(Out::Failed {
            words: FAILED_STEP.into(),
            tail: None,
        })
    } else {
        step
    }
}

/// A trace drawn as `look` says, open or folded as the person left it under `key`. A click on
/// its header opens or folds it.
fn trace_view(
    cx: &Context<SessionView>,
    p: Palette,
    traces: &Traces,
    (id, key): (ElementId, String),
    look: Look,
    reduce_motion: bool,
) -> Div {
    let default = look.open;
    let fold = if traces.is_open(&key, default) {
        Fold::Open
    } else {
        Fold::Folded(strip(&look.steps.strip))
    };
    let header = TraceHeader::new(look.state, look.words, fold);
    let header = if look.now { header.now() } else { header };
    let header = match look.elapsed {
        Some(elapsed) => header.elapsed(elapsed),
        None => header,
    };
    let header = header.on_toggle(cx.listener(move |this, _: &ClickEvent, _, cx| {
        if let Phase::Live(live) = &mut this.phase {
            live.traces.toggle(&key, default);
            cx.notify();
        }
    }));
    let rows = look.steps.rows.into_iter().map(trace_step).collect();
    trace(id, p, header, rows, reduce_motion)
}

/// The marker above the prompt of turn `id`. Its Restore button asks for the checkpoint.
fn marker_view(
    cx: &Context<SessionView>,
    p: Palette,
    id: &str,
    marker: Marker,
    reduce_motion: bool,
) -> Div {
    match marker {
        Marker::Saved { number, enabled } => {
            let restore = restore_button(p, format!("{id}/restore"), enabled).on_click(
                cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.restore_checkpoint(number, cx);
                }),
            );
            checkpoint_marker(p, number, restore)
        }
        Marker::Restoring(number) => {
            restoring_marker(format!("{id}/restoring"), p, number, reduce_motion)
        }
    }
}

/// One prompt and its reply, with the traces of the tools the agent ran between its stretches
/// of text, and the line that says how the reply ended.
pub(super) fn turn(
    cx: &Context<SessionView>,
    p: Palette,
    traces: &Traces,
    turn: Turn<'_>,
    reduce_motion: bool,
) -> Div {
    let reply_id = ElementId::from(format!("{}/reply", turn.id));
    let doing = match &turn.end {
        Some(End::Going(doing)) => Some(doing),
        _ => None,
    };
    let approval = turn.approvals.first().filter(|_| doing.is_some());
    let cut = cut(turn.reply, turn.calls, turn.settled, approval.is_some());
    let count = cut.len();
    let ends_on_trace = matches!(cut.last(), Some(Piece::Trace(_)));
    let drawn: Vec<(Div, Above)> = cut
        .into_iter()
        .enumerate()
        .map(|(k, piece)| match piece {
            Piece::Text(text) => {
                let going = doing.is_some() && k + 1 == count;
                let id = part(&reply_id, format!("text {k}"));
                reply_body(&id, p, text, going, turn.room)
            }
            Piece::Trace(calls) => {
                let id = part(&reply_id, format!("trace {k}"));
                let key = fold_key(calls, approval, &id);
                let role = role(k, count, doing);
                let look = look(
                    calls,
                    role,
                    approval.map(ApprovalRequest::tool),
                    turn.current,
                );
                let view = trace_view(cx, p, traces, (id, key), look, reduce_motion);
                (view, Above::Text)
            }
            Piece::Settled(line) => (answers::line(p, &line.how), Above::Text),
        })
        .collect();
    let above = drawn.last().map_or(Above::Nothing, |&(_, above)| above);
    let ending = turn
        .end
        .filter(|end| draws_end(end, ends_on_trace, turn.reply))
        .map(|end| reply_end(&reply_id, p, turn.reply, end, above, reduce_motion));
    let mut column: Vec<Div> = drawn.into_iter().map(|(view, _)| view).collect();
    // The ending sits in the last piece's own column, spaced by what it follows rather than by
    // the gap between pieces.
    let last = match (column.pop(), ending) {
        (Some(piece), Some(ending)) => Some(div().flex().flex_col().child(piece).child(ending)),
        (piece, ending) => piece.or(ending),
    };
    column.extend(last);
    // The cards come after the trace whose step waits on them, the last thing the turn did.
    column.extend(
        turn.approvals
            .iter()
            .map(|request| approval_card(p, request, cx)),
    );
    column.extend(turn.questions);
    let reply = if column.is_empty() {
        muted(p, NO_REPLY)
    } else {
        reply_column().gap(px(thread_column::GAP)).children(column)
    };
    let prompted = !turn.prompt.is_empty();
    let marker = turn
        .marker
        .filter(|_| prompted)
        .map(|marker| marker_view(cx, p, turn.id, marker, reduce_motion));
    div()
        .flex()
        .flex_col()
        .gap(px(thread_column::GAP))
        .children(marker)
        .children(
            prompted
                .then(|| prompt_bubble(format!("{}/prompt", turn.id), p, turn.prompt.to_owned())),
        )
        .child(reply)
}

#[cfg(test)]
mod tests {
    use ch_core::ToolStatus;
    use ch_ui::cell_row::Step;

    use super::*;

    fn call(id: &str, name: &str, status: ToolStatus) -> ToolCall {
        ToolCall {
            id: id.into(),
            name: name.into(),
            status,
            reply_at: 0,
        }
    }

    fn doing() -> Doing {
        Doing {
            state: State::Waiting,
            words: "Waiting for your answer".into(),
            elapsed: Some(Elapsed::Fixed("0:08".into())),
        }
    }

    #[test]
    fn only_the_last_piece_of_a_going_turn_is_the_one_it_is_on() {
        let doing = doing();
        assert_eq!(role(0, 3, Some(&doing)), Role::Earlier);
        assert_eq!(role(2, 3, Some(&doing)), Role::Now(&doing));
        assert_eq!(role(2, 3, None), Role::Last);
        assert_eq!(role(0, 1, None), Role::Last);
    }

    #[test]
    fn the_trace_a_turn_is_on_reads_as_its_activity_line_and_stays_open() {
        let doing = doing();
        let calls = [call("t1", "read", ToolStatus::Succeeded)];
        let now = look(&calls, Role::Now(&doing), Some("bash"), true);
        assert_eq!(now.state, State::Waiting);
        assert_eq!(now.words.as_ref(), "Waiting for your answer");
        assert_eq!(now.elapsed, doing.elapsed);
        assert!(now.now && now.open);
        assert_eq!(now.steps.strip, [Step::Done, Step::Waiting]);
    }

    #[test]
    fn a_trace_the_turn_moved_past_folds_to_what_its_calls_did() {
        let calls = [
            call("t1", "read", ToolStatus::Succeeded),
            call("t2", "bash", ToolStatus::Failed),
        ];
        let earlier = look(&calls, Role::Earlier, Some("bash"), true);
        assert_eq!(earlier.state, State::Landed);
        assert_eq!(earlier.words.as_ref(), "Read a file, ran a shell command");
        assert_eq!(earlier.elapsed, None);
        assert!(!earlier.now && !earlier.open);
        assert_eq!(earlier.steps, steps(&calls, false, None));
    }

    #[test]
    fn a_turn_that_just_stopped_at_a_failed_call_says_so_in_the_text_colour() {
        let calls = [call("t1", "bash", ToolStatus::Failed)];
        let current = look(&calls, Role::Last, None, true);
        assert_eq!(current.state, State::Failed);
        assert_eq!(current.words.as_ref(), "Stopped at a failed command");
        assert!(current.now);
        // An older turn's failure is history.
        assert!(!look(&calls, Role::Last, None, false).now);
        // A turn that ended on calls that went through is not news either.
        let done = [call("t1", "read", ToolStatus::Succeeded)];
        assert!(!look(&done, Role::Last, None, true).now);
    }

    #[test]
    fn a_request_with_no_trace_to_light_gets_one() {
        let calls = [call("t1", "read", ToolStatus::Succeeded)];
        assert_eq!(cut("", &[], &[], true), [Piece::Trace(&[])]);
        assert_eq!(
            cut("Checking.", &[], &[], true),
            [Piece::Text("Checking."), Piece::Trace(&[])]
        );
        assert_eq!(cut("", &calls, &[], true), [Piece::Trace(&calls)]);
        assert_eq!(
            cut("Checking.", &[], &[], false),
            [Piece::Text("Checking.")]
        );
        assert_eq!(cut("", &[], &[], false), []);
    }

    #[test]
    fn a_request_after_an_answered_one_gets_a_trace_of_its_own() {
        let lines = [Settled {
            spot: answers::Spot {
                reply_at: 0,
                calls: 0,
            },
            how: answers::How::Withdrawn,
        }];
        assert_eq!(
            cut("", &[], &lines, true),
            [Piece::Settled(&lines[0]), Piece::Trace(&[])]
        );
        assert_eq!(cut("", &[], &lines, false), [Piece::Settled(&lines[0])]);
    }

    #[test]
    fn the_line_under_a_reply_is_left_out_where_it_says_nothing() {
        let going = End::Going(doing());
        assert!(draws_end(&going, false, "Looking."));
        assert!(!draws_end(&going, true, "Looking."));
        let complete = End::Complete { held: false };
        assert!(draws_end(&complete, true, "Done."));
        assert!(!draws_end(&complete, true, " \n"));
        assert!(draws_end(&End::Stopped, true, ""));
        assert!(draws_end(&End::Failed, false, ""));
    }

    #[test]
    fn a_trace_keeps_its_fold_under_its_first_call_or_the_request_it_waits_on() {
        let place = ElementId::from("turn-now/reply");
        let calls = [
            call("t1", "read", ToolStatus::Succeeded),
            call("t2", "read", ToolStatus::Succeeded),
        ];
        assert_eq!(fold_key(&calls, None, &place), "t1");
        assert_eq!(fold_key(&[], None, &place), place.to_string());
    }
}
