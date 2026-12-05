//! The lines approvals and questions leave in the thread once they stop waiting.
//!
//! omp asks before a tool runs, so a card turns up between two stretches of the reply. When the
//! person answers it, or omp takes it back, a line takes the card's place at the spot the reply
//! had reached: how much text had arrived and how many tool calls had started. The thread cuts
//! the reply there, so the line keeps its place while the reply grows past it.

use ch_core::{ApprovalDecision, ToolCall};
use ch_ui::Palette;
use gpui_kit::Div;

use super::trace::lined_up;
use crate::approval_card::{answered_line, withdrawn_line};
use crate::assets::Icon;
use crate::thread_rows::settled;

/// How far the reply had got when an approval settled.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Spot {
    /// Bytes of reply text that had arrived.
    pub reply_at: usize,
    /// Tool calls the run had started.
    pub calls: usize,
}

impl Spot {
    /// The end of `reply` with `calls` started.
    pub(super) fn after(reply: &str, calls: &[ToolCall]) -> Self {
        Self {
            reply_at: reply.len(),
            calls: calls.len(),
        }
    }
}

/// How an approval stopped waiting.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum How {
    /// The person answered with `decision` at `at`, a local time of day.
    Answered {
        decision: ApprovalDecision,
        at: String,
    },
    /// omp took the request back before the person answered.
    Withdrawn,
    /// The person answered or skipped a question. Only the finished line is kept, so a secret
    /// answer is never held here.
    Asked { glyph: Icon, words: String },
}

/// An approval that stopped waiting, and where its line sits in the reply.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Settled {
    pub spot: Spot,
    pub how: How,
}

/// The line `how` leaves in the thread.
pub(super) fn line(p: Palette, how: &How) -> Div {
    match how {
        How::Answered { decision, at } => answered_line(p, *decision, at),
        How::Withdrawn => withdrawn_line(p),
        How::Asked { glyph, words } => settled(p, *glyph, words.clone()),
    }
}

/// The settled approvals of the turns this run went through.
#[derive(Debug, Default)]
pub(super) struct Answers {
    /// The turn under way's, in the order they settled.
    now: Vec<Settled>,
    /// Each finished turn's, in order and lined up with the last of the turns. Turns read back
    /// from omp come before any of these and have none.
    past: Vec<Vec<Settled>>,
    /// The core's count of requests omp took back, when last looked at.
    seen: usize,
}

impl Answers {
    /// Starts from the core's count of requests omp has already taken back, which leave no
    /// line: they were taken back before this view was there to show them.
    pub(super) fn new(withdrawn: usize) -> Self {
        Self {
            seen: withdrawn,
            ..Self::default()
        }
    }

    /// Notes that the person answered a request with `decision` at `at`, with the reply at
    /// `spot`.
    pub(super) fn answered(&mut self, decision: ApprovalDecision, at: String, spot: Spot) {
        self.add(How::Answered { decision, at }, spot);
    }

    /// Notes that a request stopped waiting as `how` says, with the reply at `spot`.
    pub(super) fn add(&mut self, how: How, spot: Spot) {
        self.now.push(Settled { spot, how });
    }

    /// Adds a line for each request omp took back since the last look, `withdrawn` being the
    /// core's count over the session and `spot` where the reply is now. Whether a line was
    /// added.
    pub(super) fn sync(&mut self, withdrawn: usize, spot: Spot) -> bool {
        let new = withdrawn.saturating_sub(self.seen);
        self.seen = withdrawn;
        let line = Settled {
            spot,
            how: How::Withdrawn,
        };
        self.now.extend(std::iter::repeat_n(line, new));
        new > 0
    }

    /// Takes the turn under way's lines, when its prompt is replaced by the next one.
    pub(super) fn take_now(&mut self) -> Vec<Settled> {
        std::mem::take(&mut self.now)
    }

    /// Keeps `lines` as the lines of a turn that has just finished.
    pub(super) fn finish_turn(&mut self, lines: Vec<Settled>) {
        self.past.push(lines);
    }

    /// Drops every line, when the turns they lined up with are replaced. The count of requests
    /// taken back stays, so those are not shown again.
    pub(super) fn forget_turns(&mut self) {
        self.now.clear();
        self.past.clear();
    }

    pub(super) fn now(&self) -> &[Settled] {
        &self.now
    }

    /// The lines of turn `index` of `turns` finished turns.
    pub(super) fn past(&self, index: usize, turns: usize) -> &[Settled] {
        lined_up(self.past.len(), index, turns)
            .and_then(|at| self.past.get(at))
            .map_or(&[], Vec::as_slice)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spot(reply_at: usize, calls: usize) -> Spot {
        Spot { reply_at, calls }
    }

    fn answered(decision: ApprovalDecision, at: &str, spot: Spot) -> Settled {
        Settled {
            spot,
            how: How::Answered {
                decision,
                at: at.to_owned(),
            },
        }
    }

    #[test]
    fn a_spot_is_the_end_of_the_reply_so_far() {
        let calls = [ToolCall {
            id: "t1".into(),
            name: "read".into(),
            status: ch_core::ToolStatus::Succeeded,
            reply_at: 0,
        }];
        assert_eq!(Spot::after("Việt", &calls), spot(6, 1));
        assert_eq!(Spot::after("", &[]), Spot::default());
    }

    #[test]
    fn an_answer_stays_with_its_turn_once_the_next_prompt_goes_out() {
        let mut answers = Answers::new(0);
        answers.answered(ApprovalDecision::ApproveOnce, "14:02".into(), spot(9, 0));
        assert_eq!(
            answers.now(),
            [answered(ApprovalDecision::ApproveOnce, "14:02", spot(9, 0))]
        );
        let lines = answers.take_now();
        answers.finish_turn(lines);
        assert_eq!(answers.now(), []);
        answers.answered(ApprovalDecision::Deny, "14:05".into(), spot(0, 0));
        let lines = answers.take_now();
        answers.finish_turn(lines);
        // Three turns on screen: one read back from omp, then the two finished here.
        assert_eq!(answers.past(0, 3), []);
        assert_eq!(
            answers.past(1, 3),
            [answered(ApprovalDecision::ApproveOnce, "14:02", spot(9, 0))]
        );
        assert_eq!(
            answers.past(2, 3),
            [answered(ApprovalDecision::Deny, "14:05", spot(0, 0))]
        );
        assert_eq!(answers.past(3, 3), [], "past the last turn");
    }

    #[test]
    fn each_request_taken_back_since_the_last_look_leaves_one_line() {
        // Two were taken back before the view opened, so they leave none.
        let mut answers = Answers::new(2);
        assert!(!answers.sync(2, spot(4, 0)));
        assert_eq!(answers.now(), []);
        assert!(answers.sync(4, spot(9, 1)));
        let withdrawn = Settled {
            spot: spot(9, 1),
            how: How::Withdrawn,
        };
        assert_eq!(answers.now(), [withdrawn.clone(), withdrawn]);
        assert!(!answers.sync(4, spot(12, 1)), "nothing new");
        assert_eq!(answers.now().len(), 2);
    }

    #[test]
    fn a_replaced_thread_drops_the_lines_but_not_the_count() {
        let mut answers = Answers::new(0);
        answers.sync(1, spot(3, 0));
        answers.answered(
            ApprovalDecision::ApproveForSession,
            "09:30".into(),
            spot(3, 0),
        );
        let lines = answers.take_now();
        answers.finish_turn(lines);
        answers.forget_turns();
        assert_eq!((answers.now(), answers.past(0, 1)), (&[][..], &[][..]));
        assert!(!answers.sync(1, spot(0, 0)), "already shown once");
        assert!(answers.sync(2, spot(0, 0)));
    }

    #[test]
    fn an_answered_question_keeps_its_line_in_order_with_the_approvals() {
        let mut answers = Answers::new(0);
        answers.answered(ApprovalDecision::Deny, "14:01".into(), spot(2, 0));
        let asked = How::Asked {
            glyph: Icon::Check,
            words: "Answered by you, 14:02: SQLite".into(),
        };
        answers.add(asked.clone(), spot(5, 1));
        assert_eq!(
            answers.now(),
            [
                answered(ApprovalDecision::Deny, "14:01", spot(2, 0)),
                Settled {
                    spot: spot(5, 1),
                    how: asked,
                },
            ]
        );
    }

    #[test]
    fn a_count_that_went_down_adds_nothing_and_counts_on_from_there() {
        let mut answers = Answers::new(3);
        assert!(!answers.sync(1, spot(0, 0)));
        assert!(answers.sync(2, spot(0, 0)));
        assert_eq!(answers.now().len(), 1);
    }
}
