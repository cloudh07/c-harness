//! How the turn on screen ends: still going, with the activity line saying what the agent is
//! doing now, or settled in one of the ways the board draws a reply ending.

use ch_core::{ApprovalRequest, Failure, QuestionRequest, SessionState, ToolCall, ToolStatus};
use gpui_kit::ElementId;

use super::{Live, is_working};
use crate::reply_rows::{Doing, End};
use crate::view_model::{Signals, now};

/// What the screen knows about the turn on it.
#[derive(Clone, Copy, Debug)]
struct Facts<'a> {
    state: SessionState,
    /// The runner's output has ended, so nothing more of this turn will arrive.
    closed: bool,
    /// The person stopped this turn.
    stopped: bool,
    /// omp exited without being asked to.
    agent_exited: bool,
    /// The reply text that has arrived so far.
    reply: &'a str,
}

/// Where the turn has come to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Close {
    Going,
    Complete,
    Stopped,
    Failed,
    /// Settled with no text to show.
    NoReply,
}

fn close(facts: Facts) -> Close {
    let working = is_working(facts.state);
    if working && !facts.closed {
        return Close::Going;
    }
    if facts.reply.is_empty() {
        return Close::NoReply;
    }
    if facts.stopped {
        return Close::Stopped;
    }
    // Still working when the runner's output ended: the agent went with it.
    if facts.agent_exited || working {
        return Close::Failed;
    }
    Close::Complete
}

/// How the turn on screen ends, or `None` when it settled with no reply. A line worth timing
/// keys its clock by the session and by what it times.
pub(super) fn end(live: &Live) -> Option<End> {
    let session = live.driver.session();
    let facts = Facts {
        state: session.state(),
        closed: live.driver.closed(),
        stopped: live.stopped,
        agent_exited: session.failure().is_some_and(Failure::agent_exited),
        reply: live.driver.reply(),
    };
    match close(facts) {
        Close::Going => {
            let signals = Signals {
                approval: session
                    .pending_approvals()
                    .first()
                    .map(ApprovalRequest::id)
                    .or_else(|| session.pending_questions().first().map(QuestionRequest::id)),
                retrying: session.retrying(),
                wait: session.reply_wait(),
                late: live.driver.first_reply_late(),
                tool: running_tool(session.run_tool_calls()),
                writing: !facts.reply.is_empty(),
            };
            let key = &live.session;
            Some(End::Going(Doing::new(now(&signals), |since| {
                ElementId::from(format!("{key}/{since}"))
            })))
        }
        Close::Complete => Some(End::Complete { held: false }),
        Close::Stopped => Some(End::Stopped),
        Close::Failed => Some(End::Failed),
        Close::NoReply => None,
    }
}

/// The latest call of this run still going, as its id and tool name.
fn running_tool(calls: &[ToolCall]) -> Option<(&str, &str)> {
    calls
        .iter()
        .rev()
        .find(|call| call.status == ToolStatus::Running)
        .map(|call| (call.id.as_str(), call.name.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(state: SessionState) -> Facts<'static> {
        Facts {
            state,
            closed: false,
            stopped: false,
            agent_exited: false,
            reply: "The test races the checkpoint writer.",
        }
    }

    #[test]
    fn a_turn_the_agent_is_still_on_is_going_until_it_settles() {
        for state in [
            SessionState::Starting,
            SessionState::Running,
            SessionState::NeedsYou,
        ] {
            assert_eq!(close(facts(state)), Close::Going, "{state:?}");
            let quiet = Facts {
                reply: "",
                ..facts(state)
            };
            assert_eq!(close(quiet), Close::Going, "{state:?} before any text");
            // A stop was sent and omp has not ended yet.
            let stopping = Facts {
                stopped: true,
                ..facts(state)
            };
            assert_eq!(close(stopping), Close::Going, "{state:?} while stopping");
        }
    }

    #[test]
    fn a_settled_turn_ends_the_way_it_settled() {
        assert_eq!(close(facts(SessionState::NeedsReview)), Close::Complete);
        assert_eq!(close(facts(SessionState::Idle)), Close::Complete);
        let stopped = Facts {
            stopped: true,
            ..facts(SessionState::NeedsReview)
        };
        assert_eq!(close(stopped), Close::Stopped);
        let crashed = Facts {
            agent_exited: true,
            ..facts(SessionState::Failed)
        };
        assert_eq!(close(crashed), Close::Failed);
        // A failure that is not omp exiting keeps the reply whole; the failure callout says why.
        assert_eq!(close(facts(SessionState::Failed)), Close::Complete);
    }

    #[test]
    fn a_runner_that_went_away_mid_turn_fails_the_reply() {
        let gone = Facts {
            closed: true,
            ..facts(SessionState::Running)
        };
        assert_eq!(close(gone), Close::Failed);
        let stopped_then_gone = Facts {
            stopped: true,
            ..gone
        };
        assert_eq!(close(stopped_then_gone), Close::Stopped);
    }

    #[test]
    fn a_settled_turn_without_text_has_no_reply() {
        for facts in [
            facts(SessionState::NeedsReview),
            Facts {
                stopped: true,
                ..facts(SessionState::Idle)
            },
            Facts {
                agent_exited: true,
                ..facts(SessionState::Failed)
            },
            Facts {
                closed: true,
                ..facts(SessionState::Running)
            },
        ] {
            let quiet = Facts { reply: "", ..facts };
            assert_eq!(close(quiet), Close::NoReply, "{facts:?}");
        }
    }

    #[test]
    fn the_line_names_the_latest_call_still_going() {
        let call = |id: &str, name: &str, status| ToolCall {
            id: id.into(),
            name: name.into(),
            status,
            reply_at: 0,
        };
        let calls = [
            call("t1", "read", ToolStatus::Running),
            call("t2", "bash", ToolStatus::Running),
            call("t3", "edit", ToolStatus::Succeeded),
        ];
        assert_eq!(running_tool(&calls), Some(("t2", "bash")));
        assert_eq!(running_tool(&calls[2..]), None);
        assert_eq!(running_tool(&[]), None);
    }
}
