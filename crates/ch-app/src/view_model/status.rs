//! A session's state as a status chip shows it: a mark, one word, and the color of that word.
//!
//! A state at rest keeps its nine-cell pattern and a state at work, Starting or Running, takes
//! the ring, as the board draws the chip. The sidebar row is the one place Running shows the
//! moving Working cells instead. Color comes only with an outcome that asks for the person: amber
//! when it is their turn, red when the run failed. A landed session stays neutral.

use ch_core::SessionState;
use ch_ui::Palette;
use ch_ui::cells::State;

/// The seven states the core reports, in its order.
pub const SESSION_STATES: [SessionState; 7] = [
    SessionState::Idle,
    SessionState::Starting,
    SessionState::Running,
    SessionState::NeedsYou,
    SessionState::NeedsReview,
    SessionState::Landed,
    SessionState::Failed,
];

/// What comes before a status word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusMark {
    /// A nine-cell pattern, moving or still.
    Cells(State),
    /// The loading ring.
    Ring,
}

pub fn status_mark(state: SessionState) -> StatusMark {
    match state {
        SessionState::Idle => StatusMark::Cells(State::Idle),
        SessionState::Starting | SessionState::Running => StatusMark::Ring,
        SessionState::NeedsYou => StatusMark::Cells(State::NeedsYou),
        SessionState::NeedsReview => StatusMark::Cells(State::Review),
        SessionState::Landed => StatusMark::Cells(State::Landed),
        SessionState::Failed => StatusMark::Cells(State::Failed),
    }
}

/// The mark a session row leads with. A running session shows the moving Working cells, so the
/// ring is kept for what is only starting; every other state is marked as the chip marks it.
pub fn row_mark(state: SessionState) -> StatusMark {
    match state {
        SessionState::Running => StatusMark::Cells(State::Working),
        SessionState::Idle
        | SessionState::Starting
        | SessionState::NeedsYou
        | SessionState::NeedsReview
        | SessionState::Landed
        | SessionState::Failed => status_mark(state),
    }
}

/// The chip's word. Shorter than [`super::state_label`], which the session header uses.
pub fn status_word(state: SessionState) -> &'static str {
    match state {
        SessionState::Idle => "Idle",
        SessionState::Starting => "Starting",
        SessionState::Running => "Running",
        SessionState::NeedsYou => "Needs you",
        SessionState::NeedsReview => "Needs review",
        SessionState::Landed => "Landed",
        SessionState::Failed => "Failed",
    }
}

/// The color of the chip's word. A cell mark keeps its own state's color.
pub fn status_color(p: Palette, state: SessionState) -> u32 {
    match state {
        SessionState::NeedsYou => p.signal,
        SessionState::Failed => p.danger,
        SessionState::Idle
        | SessionState::Starting
        | SessionState::Running
        | SessionState::NeedsReview
        | SessionState::Landed => p.text_muted,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ch_ui::{DARK, LIGHT};

    /// Fails to build when the core adds a state, so the list cannot fall behind it.
    fn place(state: SessionState) -> usize {
        match state {
            SessionState::Idle => 0,
            SessionState::Starting => 1,
            SessionState::Running => 2,
            SessionState::NeedsYou => 3,
            SessionState::NeedsReview => 4,
            SessionState::Landed => 5,
            SessionState::Failed => 6,
        }
    }

    #[test]
    fn the_states_are_listed_once_each_in_the_core_order() {
        for (i, state) in SESSION_STATES.into_iter().enumerate() {
            assert_eq!(place(state), i, "{state:?}");
        }
    }

    #[test]
    fn the_chip_says_the_boards_words() {
        assert_eq!(
            SESSION_STATES.map(status_word),
            [
                "Idle",
                "Starting",
                "Running",
                "Needs you",
                "Needs review",
                "Landed",
                "Failed"
            ]
        );
    }

    #[test]
    fn the_states_at_work_take_the_ring_and_the_rest_keep_their_cells() {
        assert_eq!(
            SESSION_STATES.map(status_mark),
            [
                StatusMark::Cells(State::Idle),
                StatusMark::Ring,
                StatusMark::Ring,
                StatusMark::Cells(State::NeedsYou),
                StatusMark::Cells(State::Review),
                StatusMark::Cells(State::Landed),
                StatusMark::Cells(State::Failed),
            ]
        );
    }

    #[test]
    fn a_running_row_shows_the_working_cells_and_the_rest_match_the_chip() {
        assert_eq!(
            row_mark(SessionState::Running),
            StatusMark::Cells(State::Working)
        );
        assert_eq!(row_mark(SessionState::Starting), StatusMark::Ring);
        for state in SESSION_STATES {
            if state != SessionState::Running {
                assert_eq!(row_mark(state), status_mark(state), "{state:?}");
            }
        }
    }

    #[test]
    fn only_your_turn_and_a_failure_are_colored() {
        for p in [LIGHT, DARK] {
            assert_eq!(status_color(p, SessionState::NeedsYou), p.signal);
            assert_eq!(status_color(p, SessionState::Failed), p.danger);
            for state in [
                SessionState::Idle,
                SessionState::Starting,
                SessionState::Running,
                SessionState::NeedsReview,
                SessionState::Landed,
            ] {
                assert_eq!(status_color(p, state), p.text_muted, "{state:?}");
            }
        }
    }
}
