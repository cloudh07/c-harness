//! The nine-cell mark as plain numbers: which cells each state lights, the sizes, and how the
//! Working mark's orbit lights and dims its cells over a cycle.
//!
//! Nine square cells sit in a 3 by 3 grid, numbered 1 to 9 in reading order. Each state lights a
//! fixed pattern, and the cells it leaves out show the text color at [`OFF_ALPHA`]. The mark is
//! for states at rest and for the agent's own activity. Ordinary loading takes the ring in
//! [`crate::ring`].

use crate::Palette;

/// A state the mark shows, in the board's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// No run yet: the centre cell.
    Idle,
    /// Waiting: the middle row.
    Waiting,
    /// The agent is at work: the outer eight cells, going round.
    Working,
    /// Held until the user answers: all nine cells, still.
    NeedsYou,
    /// Changes are ready for review: the lower-left half, diagonal included.
    Review,
    /// Landed: a tick.
    Landed,
    /// Failed: a cross.
    Failed,
    /// Writing: one full line and part of another.
    Writing,
}

/// How each cell shows, cells 1 to 9 at indices 0 to 8: `None` for an unlit cell, or the share of
/// the state's color a lit cell takes.
pub type Frame = [Option<f32>; 9];

/// One size of the mark: the side of a cell and the space between two cells.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    pub cell: f32,
    pub gap: f32,
}

impl Size {
    /// The side of the whole mark.
    #[must_use]
    pub fn side(self) -> f32 {
        3.0 * self.cell + 2.0 * self.gap
    }

    /// The corner radius of one cell.
    #[must_use]
    pub fn radius(self) -> f32 {
        self.cell / 6.0
    }
}

/// 11 px: in a list row, a trace header, a chip.
pub const ROW: Size = Size {
    cell: 3.0,
    gap: 1.0,
};
/// 16 px: in the top bar.
pub const BAR: Size = Size {
    cell: 4.0,
    gap: 2.0,
};
/// 32 px: a strip of states side by side.
pub const STRIP: Size = Size {
    cell: 8.0,
    gap: 4.0,
};
/// 48 px: an empty thread.
pub const HERO: Size = Size {
    cell: 12.0,
    gap: 6.0,
};
/// Every size, smallest first.
pub const SIZES: [Size; 4] = [ROW, BAR, STRIP, HERO];

/// An unlit cell: the text color at this alpha.
pub const OFF_ALPHA: f32 = 0.10;
const UNLIT: Frame = [None; 9];

/// One trip round the outer cells.
pub const ORBIT_MS: u64 = 1200;
/// The outer cells in the order the orbit visits them, clockwise from the top left.
pub const ORBIT_PATH: [u8; 8] = [1, 2, 3, 6, 9, 8, 7, 4];
/// What an outer cell shows between visits.
pub const ORBIT_REST: f32 = 0.14;
/// One cell's share of a trip, as (share of the trip since the head was on it, alpha): it is
/// fully lit as the head arrives, fades to half over a quarter trip, then settles at
/// [`ORBIT_REST`] by the half and stays there until the head comes round again.
const ORBIT_KEYS: [(f32, f32); 3] = [(0.0, 1.0), (0.25, 0.5), (0.5, ORBIT_REST)];
/// The orbit at rest when motion is reduced: a comet with its head at cell 9 and a four-cell
/// tail. The other outer cells stay at [`ORBIT_REST`].
const ORBIT_STILL: [(u8, f32); 5] = [(1, 0.22), (2, 0.34), (3, 0.50), (6, 0.70), (9, 1.0)];

impl State {
    /// Every state, in the board's order.
    pub const ALL: [State; 8] = [
        State::Idle,
        State::Waiting,
        State::Working,
        State::NeedsYou,
        State::Review,
        State::Landed,
        State::Failed,
        State::Writing,
    ];

    /// The board's name for the state.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            State::Idle => "Idle",
            State::Waiting => "Waiting",
            State::Working => "Working",
            State::NeedsYou => "Needs you",
            State::Review => "Ready for review",
            State::Landed => "Landed",
            State::Failed => "Failed",
            State::Writing => "Writing",
        }
    }

    /// The cells this state lights, by number.
    #[must_use]
    pub fn lit(self) -> &'static [u8] {
        match self {
            State::Idle => &[5],
            State::Waiting => &[4, 5, 6],
            State::Working => &[1, 2, 3, 4, 6, 7, 8, 9],
            State::NeedsYou => &[1, 2, 3, 4, 5, 6, 7, 8, 9],
            State::Review => &[1, 4, 5, 7, 8, 9],
            State::Landed => &[3, 4, 6, 8],
            State::Failed => &[1, 3, 5, 7, 9],
            State::Writing => &[1, 2, 3, 7, 8],
        }
    }

    /// The color of the lit cells. Amber and red are kept for the two states that want the user.
    #[must_use]
    pub fn color(self, p: &Palette) -> u32 {
        match self {
            State::Idle | State::Waiting => p.text_faint,
            State::Working | State::Review | State::Writing => p.text,
            State::NeedsYou => p.signal,
            State::Landed => p.text_muted,
            State::Failed => p.danger,
        }
    }

    /// Whether the mark moves while it is on screen. Only Working does for now: the board also
    /// sweeps Waiting and types Writing, and nothing in the app shows those two states yet.
    #[must_use]
    pub fn moves(self) -> bool {
        self == State::Working
    }

    /// The mark at `phase` of its cycle, where 0.0 and 1.0 are the same moment. A state that does
    /// not move is the same at every phase.
    #[must_use]
    pub fn frame(self, phase: f32) -> Frame {
        if !self.moves() {
            return self.still();
        }
        let phase = phase.rem_euclid(1.0);
        let mut frame = UNLIT;
        for (step, cell) in (0u8..).zip(ORBIT_PATH) {
            let since_head = (phase - f32::from(step) / 8.0).rem_euclid(1.0);
            frame[usize::from(cell - 1)] = Some(orbit_alpha(since_head));
        }
        frame
    }

    /// The mark as it stands when motion is reduced. Working rests as a comet, which is not its
    /// first moving frame.
    #[must_use]
    pub fn still(self) -> Frame {
        let mut frame = UNLIT;
        for &cell in self.lit() {
            frame[usize::from(cell - 1)] = Some(1.0);
        }
        if self == State::Working {
            for cell in ORBIT_PATH {
                frame[usize::from(cell - 1)] = Some(ORBIT_REST);
            }
            for (cell, alpha) in ORBIT_STILL {
                frame[usize::from(cell - 1)] = Some(alpha);
            }
        }
        frame
    }
}

/// An outer cell's alpha, `since_head` of a trip after the orbit's head was on it.
fn orbit_alpha(since_head: f32) -> f32 {
    for pair in ORBIT_KEYS.windows(2) {
        let ((from_at, from), (to_at, to)) = (pair[0], pair[1]);
        if since_head < to_at {
            return from + (to - from) * (since_head - from_at) / (to_at - from_at);
        }
    }
    ORBIT_REST
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DARK, LIGHT};

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    fn alpha(frame: &Frame, cell: u8) -> Option<f32> {
        frame[usize::from(cell - 1)]
    }

    fn same(a: &Frame, b: &Frame) -> bool {
        a.iter().zip(b).all(|pair| match pair {
            (Some(a), Some(b)) => close(*a, *b),
            (None, None) => true,
            _ => false,
        })
    }

    #[test]
    fn each_state_lights_the_cells_on_the_board() {
        let lit = |state: State| -> Vec<u8> {
            (1..=9)
                .filter(|&cell| alpha(&state.still(), cell).is_some())
                .collect()
        };
        assert_eq!(lit(State::Idle), [5]);
        assert_eq!(lit(State::Waiting), [4, 5, 6]);
        assert_eq!(lit(State::Working), [1, 2, 3, 4, 6, 7, 8, 9]);
        assert_eq!(lit(State::NeedsYou), [1, 2, 3, 4, 5, 6, 7, 8, 9]);
        assert_eq!(lit(State::Review), [1, 4, 5, 7, 8, 9]);
        assert_eq!(lit(State::Landed), [3, 4, 6, 8]);
        assert_eq!(lit(State::Failed), [1, 3, 5, 7, 9]);
        assert_eq!(lit(State::Writing), [1, 2, 3, 7, 8]);
    }

    #[test]
    fn no_two_states_light_the_same_cells() {
        for (i, a) in State::ALL.iter().enumerate() {
            for b in &State::ALL[i + 1..] {
                assert_ne!(a.lit(), b.lit(), "{a:?} and {b:?}");
            }
        }
    }

    #[test]
    fn the_orbit_starts_with_its_head_on_cell_one_and_a_three_cell_tail() {
        let frame = State::Working.frame(0.0);
        for (cell, want) in [(1, 1.0), (4, 0.75), (7, 0.5), (8, 0.32)] {
            let got = alpha(&frame, cell).unwrap();
            assert!(close(got, want), "cell {cell}: {got}");
        }
        for cell in [2, 3, 6, 9] {
            assert!(
                close(alpha(&frame, cell).unwrap(), ORBIT_REST),
                "cell {cell}"
            );
        }
        assert_eq!(alpha(&frame, 5), None, "the centre is never lit");
    }

    #[test]
    fn the_head_moves_one_cell_clockwise_each_eighth_of_a_trip() {
        for (step, cell) in (0u8..).zip(ORBIT_PATH) {
            let frame = State::Working.frame(f32::from(step) / 8.0);
            assert!(close(alpha(&frame, cell).unwrap(), 1.0), "step {step}");
            assert_eq!(alpha(&frame, 5), None, "step {step}");
        }
    }

    #[test]
    fn the_orbit_repeats_every_trip() {
        for phase in [0.0, 0.1, 0.37, 0.9] {
            let once = State::Working.frame(phase);
            assert!(same(&once, &State::Working.frame(phase + 1.0)), "{phase}");
            assert!(same(&once, &State::Working.frame(phase - 1.0)), "{phase}");
        }
    }

    #[test]
    fn the_still_orbit_is_a_comet_with_its_head_on_cell_nine() {
        let frame = State::Working.still();
        for (cell, want) in [
            (9, 1.0),
            (6, 0.7),
            (3, 0.5),
            (2, 0.34),
            (1, 0.22),
            (8, ORBIT_REST),
            (7, ORBIT_REST),
            (4, ORBIT_REST),
        ] {
            let got = alpha(&frame, cell).unwrap();
            assert!(close(got, want), "cell {cell}: {got}");
        }
        assert_eq!(alpha(&frame, 5), None);
        assert!(
            !same(&frame, &State::Working.frame(0.0)),
            "the board draws them apart"
        );
    }

    #[test]
    fn a_state_that_does_not_move_is_fully_lit_at_every_phase() {
        for state in State::ALL.into_iter().filter(|state| !state.moves()) {
            let still = state.still();
            assert!(still.iter().flatten().all(|&a| close(a, 1.0)), "{state:?}");
            for phase in [0.0, 0.3, 0.8] {
                assert!(same(&state.frame(phase), &still), "{state:?} at {phase}");
            }
        }
    }

    #[test]
    fn the_sizes_match_the_board() {
        for (size, side) in SIZES.into_iter().zip([11.0, 16.0, 32.0, 48.0]) {
            assert!(close(size.side(), side), "{size:?}");
            assert!(close(size.radius(), size.cell / 6.0), "{size:?}");
        }
    }

    #[test]
    fn only_needs_you_and_failed_take_a_hue() {
        for p in [LIGHT, DARK] {
            assert_eq!(State::NeedsYou.color(&p), p.signal);
            assert_eq!(State::Failed.color(&p), p.danger);
            for state in State::ALL {
                if !matches!(state, State::NeedsYou | State::Failed) {
                    assert!(
                        [p.text, p.text_muted, p.text_faint].contains(&state.color(&p)),
                        "{state:?}"
                    );
                }
            }
        }
    }
}
