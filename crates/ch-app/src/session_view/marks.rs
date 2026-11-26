//! The checkpoint each prompt in the thread can rewind to.
//!
//! The core knows which checkpoint the working tree matches while nothing has touched the tree
//! since a save or a restore. A prompt sent then gets a marker above it: restoring that
//! checkpoint puts the worktree back to how it was before the prompt.

use ch_protocol::runner::Checkpoint;

use super::trace::lined_up;

/// The marker above a prompt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Marker {
    /// Checkpoint `number`, whose Restore button can be pressed when `enabled`.
    Saved { number: u32, enabled: bool },
    /// Checkpoint `number` is being restored.
    Restoring(u32),
}

/// The marker over a prompt sent while the tree matched checkpoint `mark`. Checkpoint 0, the
/// commit the session started from, has none, and neither has a checkpoint the runner no longer
/// keeps. `restoring` is the checkpoint a restore under way is putting back.
pub(super) fn marker(
    mark: Option<u32>,
    kept: &[Checkpoint],
    restoring: Option<u32>,
    can_restore: bool,
) -> Option<Marker> {
    let number = mark.filter(|&n| n > 0 && kept.iter().any(|c| c.turn == n))?;
    Some(if restoring == Some(number) {
        Marker::Restoring(number)
    } else {
        Marker::Saved {
            number,
            enabled: can_restore,
        }
    })
}

/// The checkpoints the prompts this run sent can rewind to.
#[derive(Debug, Default)]
pub(super) struct Marks {
    /// The prompt under way's.
    now: Option<u32>,
    /// Each finished turn's, in order and lined up with the last of the turns. Turns read back
    /// from omp come before any of these and have none.
    past: Vec<Option<u32>>,
}

impl Marks {
    /// Keeps the prompt under way's mark as the mark of a turn that has just finished.
    pub(super) fn finish_turn(&mut self) {
        let now = self.now.take();
        self.past.push(now);
    }

    /// Notes the checkpoint the tree matched, if known, when a prompt went out.
    pub(super) fn sent(&mut self, tree_at: Option<u32>) {
        self.now = tree_at;
    }

    /// Drops every mark, when the turns they lined up with are replaced.
    pub(super) fn forget_turns(&mut self) {
        *self = Self::default();
    }

    pub(super) fn now(&self) -> Option<u32> {
        self.now
    }

    /// The mark of turn `index` of `turns` finished turns.
    pub(super) fn past(&self, index: usize, turns: usize) -> Option<u32> {
        lined_up(self.past.len(), index, turns)
            .and_then(|at| self.past.get(at))
            .copied()
            .flatten()
    }

    /// Whether a prompt on screen has checkpoint `number` as its mark.
    pub(super) fn shows(&self, number: u32) -> bool {
        self.past
            .iter()
            .chain([&self.now])
            .any(|mark| *mark == Some(number))
    }
}

#[cfg(test)]
mod tests {
    use ch_protocol::runner::CheckpointKind;

    use super::*;

    fn kept(turns: &[u32]) -> Vec<Checkpoint> {
        turns
            .iter()
            .map(|&turn| Checkpoint {
                turn,
                commit: format!("{turn:040}"),
                kind: CheckpointKind::Run,
                at: 1,
            })
            .collect()
    }

    #[test]
    fn a_prompts_mark_moves_to_its_turn_when_the_next_one_goes_out() {
        let mut marks = Marks::default();
        marks.sent(None);
        assert_eq!(marks.now(), None);
        marks.finish_turn();
        marks.sent(Some(1));
        assert_eq!(marks.now(), Some(1));
        marks.finish_turn();
        marks.sent(Some(2));
        // Two turns read back from omp sit before this run's two.
        assert_eq!(marks.past(0, 4), None);
        assert_eq!(marks.past(2, 4), None);
        assert_eq!(marks.past(3, 4), Some(1));
        assert_eq!(marks.past(4, 4), None, "past the last turn");
        assert!(marks.shows(1) && marks.shows(2) && !marks.shows(3));

        marks.forget_turns();
        assert_eq!((marks.now(), marks.past(0, 1)), (None, None));
        assert!(!marks.shows(2));
    }

    #[test]
    fn only_a_kept_checkpoint_after_the_start_gets_a_marker() {
        let kept = kept(&[2, 3]);
        assert_eq!(marker(None, &kept, None, true), None);
        assert_eq!(marker(Some(0), &kept, None, true), None, "the start");
        assert_eq!(
            marker(Some(1), &kept, None, true),
            None,
            "dropped from the list"
        );
        assert_eq!(
            marker(Some(2), &kept, None, false),
            Some(Marker::Saved {
                number: 2,
                enabled: false
            })
        );
    }

    #[test]
    fn the_checkpoint_being_restored_says_so() {
        let kept = kept(&[2, 3]);
        assert_eq!(
            marker(Some(2), &kept, Some(2), false),
            Some(Marker::Restoring(2))
        );
        assert_eq!(
            marker(Some(3), &kept, Some(2), false),
            Some(Marker::Saved {
                number: 3,
                enabled: false
            })
        );
    }
}
