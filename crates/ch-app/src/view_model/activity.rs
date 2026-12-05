//! The activity line under a turn in flight: what the agent is doing now, in the board's words,
//! and the nine-cell state beside it. A wait worth timing names the thing it waits on, so the
//! clock beside it starts again when that thing changes: a new approval, a new call, a new wait
//! for the model.

use ch_core::{ReplyWait, Retrying};
use ch_ui::cells::State;

use super::Action;

/// Held on an approval or a question.
pub const ANSWER: &str = "Waiting for your answer";
/// Sent, and the model has said nothing yet.
pub const FIRST_REPLY: &str = "Waiting for the first reply";
/// The model has said nothing for longer than the driver allows.
pub const LATE: &str = "Still waiting. This is taking longer than usual";
/// Reply text is arriving.
pub const WRITING: &str = "Writing";
/// At work with nothing more specific to say, such as while the model thinks.
pub const WORKING: &str = "Working";

/// What the session says about the turn in flight.
#[derive(Clone, Copy, Debug, Default)]
pub struct Signals<'a> {
    /// The id of the oldest approval omp is waiting on, else of the oldest question.
    pub approval: Option<&'a str>,
    pub retrying: Option<&'a Retrying>,
    /// The wait for the model's first word.
    pub wait: Option<ReplyWait>,
    /// That wait is past the deadline.
    pub late: bool,
    /// The id and tool name of the latest call of this run still going.
    pub tool: Option<(&'a str, &'a str)>,
    /// Reply text has arrived in this turn.
    pub writing: bool,
}

/// The activity line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Now {
    pub state: State,
    pub words: String,
    /// What the line's clock times, or `None` when the line has no clock.
    pub since: Option<String>,
}

/// The line for the turn in flight. Held on the person comes first, then a retry, the wait for
/// the model, a call that is running, and the reply arriving.
pub fn now(signals: &Signals) -> Now {
    let line = |state, words: &str, since: Option<String>| Now {
        state,
        words: words.to_owned(),
        since,
    };
    if let Some(id) = signals.approval {
        return line(State::NeedsYou, ANSWER, Some(format!("approval-{id}")));
    }
    if let Some(retrying) = signals.retrying {
        return line(State::Waiting, &retry_words(retrying), None);
    }
    if let Some(wait) = signals.wait {
        let words = if signals.late { LATE } else { FIRST_REPLY };
        return line(State::Waiting, words, Some(format!("wait-{}", wait.epoch)));
    }
    if let Some((id, tool)) = signals.tool {
        let words = Action::of(tool).doing();
        return line(State::Working, words, Some(format!("tool-{id}")));
    }
    if signals.writing {
        return line(State::Writing, WRITING, None);
    }
    line(State::Working, WORKING, None)
}

/// "Retrying, attempt 2 of 3. 529 overloaded": the count as far as omp gave it, then the first
/// line of its reason.
pub fn retry_words(retrying: &Retrying) -> String {
    let head = match (retrying.attempt, retrying.max_attempts) {
        (Some(attempt), Some(max)) => format!("Retrying, attempt {attempt} of {max}"),
        (Some(attempt), None) => format!("Retrying, attempt {attempt}"),
        _ => "Retrying".to_owned(),
    };
    match retrying
        .reason
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
    {
        Some(reason) => format!("{head}. {reason}"),
        None => head,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn retrying(attempt: Option<u32>, max_attempts: Option<u32>, reason: &str) -> Retrying {
        Retrying {
            attempt,
            max_attempts,
            reason: reason.into(),
        }
    }

    const WAIT: ReplyWait = ReplyWait {
        epoch: 3,
        delay_ms: 0,
    };

    #[test]
    fn an_approval_holds_the_line_over_everything_else() {
        let retry = retrying(Some(2), Some(3), "529");
        let signals = Signals {
            approval: Some("ui_1"),
            retrying: Some(&retry),
            wait: Some(WAIT),
            tool: Some(("t1", "bash")),
            writing: true,
            ..Signals::default()
        };
        assert_eq!(
            now(&signals),
            Now {
                state: State::NeedsYou,
                words: ANSWER.into(),
                since: Some("approval-ui_1".into()),
            }
        );
    }

    #[test]
    fn a_retry_says_so_without_a_clock() {
        let retry = retrying(Some(2), Some(3), "The provider is overloaded");
        let signals = Signals {
            retrying: Some(&retry),
            wait: Some(WAIT),
            ..Signals::default()
        };
        let line = now(&signals);
        assert_eq!(line.state, State::Waiting);
        assert_eq!(
            line.words,
            "Retrying, attempt 2 of 3. The provider is overloaded"
        );
        assert_eq!(line.since, None);
    }

    #[test]
    fn the_wait_for_the_first_word_times_itself_and_says_when_it_is_late() {
        let waiting = Signals {
            wait: Some(WAIT),
            tool: Some(("t1", "bash")),
            ..Signals::default()
        };
        let line = now(&waiting);
        assert_eq!(
            (line.state, line.words.as_str(), line.since.as_deref()),
            (State::Waiting, FIRST_REPLY, Some("wait-3"))
        );
        let late = now(&Signals {
            late: true,
            ..waiting
        });
        assert_eq!(late.words, LATE);
        assert_eq!(late.since.as_deref(), Some("wait-3"), "the same clock");
    }

    #[test]
    fn a_running_call_says_what_it_does_and_times_itself() {
        let signals = Signals {
            tool: Some(("t7", "bash")),
            writing: true,
            ..Signals::default()
        };
        assert_eq!(
            now(&signals),
            Now {
                state: State::Working,
                words: "Running a shell command".into(),
                since: Some("tool-t7".into()),
            }
        );
    }

    #[test]
    fn text_arriving_is_writing_and_otherwise_the_agent_is_working() {
        let writing = now(&Signals {
            writing: true,
            ..Signals::default()
        });
        assert_eq!(
            (writing.state, writing.words.as_str()),
            (State::Writing, WRITING)
        );
        assert_eq!(writing.since, None);
        let working = now(&Signals::default());
        assert_eq!(
            (working.state, working.words.as_str()),
            (State::Working, WORKING)
        );
        assert_eq!(working.since, None);
    }

    #[test]
    fn a_retry_gives_omps_count_as_far_as_it_goes() {
        let cases = [
            (
                retrying(Some(2), Some(3), "529"),
                "Retrying, attempt 2 of 3. 529",
            ),
            (retrying(Some(2), None, "529"), "Retrying, attempt 2. 529"),
            (retrying(None, Some(3), "529"), "Retrying. 529"),
            (retrying(Some(1), Some(3), ""), "Retrying, attempt 1 of 3"),
            (
                retrying(None, None, "\n  overloaded\nretry-after: 4"),
                "Retrying. overloaded",
            ),
        ];
        for (retry, words) in cases {
            assert_eq!(retry_words(&retry), words);
        }
    }
}
