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
/// The orbit at rest when motion is reduced: a comet with its head at cell 9 and a four-cell
/// tail. The other outer cells stay at [`ORBIT_REST`].
const ORBIT_STILL: [(u8, f32); 5] = [(1, 0.22), (2, 0.34), (3, 0.50), (6, 0.70), (9, 1.0)];

/// One pass of Waiting's light across the middle row.
pub const SWEEP_MS: u64 = 1400;
/// One line of Writing typed and faded.
pub const TYPE_MS: u64 = 1600;

/// How a moving state's cells change over one cycle. Every moving cell follows the same alpha
/// keys, but runs `lead` of a cycle ahead of the shared clock, as a negative CSS
/// `animation-delay` does on the board.
struct Pattern {
    ms: u64,
    /// (cell, lead), the lead as a share of the cycle.
    cells: &'static [(u8, f32)],
    /// (share of the cycle, alpha), from 0.0 to 1.0.
    keys: &'static [(f32, f32)],
    /// The easing within each pair of keys: linear, or this CSS cubic Bezier.
    ease: Option<[f32; 4]>,
}

/// Working: the head goes clockwise from cell 1, one cell each eighth of a trip. A cell is fully
/// lit as the head arrives, fades to half over a quarter trip, then settles at [`ORBIT_REST`]
/// by the half and stays there until the head comes round again.
const ORBIT: Pattern = Pattern {
    ms: ORBIT_MS,
    cells: &[
        (1, 0.0),
        (2, 0.875),
        (3, 0.75),
        (6, 0.625),
        (9, 0.5),
        (8, 0.375),
        (7, 0.25),
        (4, 0.125),
    ],
    keys: &[
        (0.0, 1.0),
        (0.25, 0.5),
        (0.5, ORBIT_REST),
        (1.0, ORBIT_REST),
    ],
    ease: None,
};

/// Waiting: a soft light crosses the middle row left to right, 180 ms from one cell to the
/// next, with the centre at its brightest as the cycle starts.
const SWEEP: Pattern = Pattern {
    ms: SWEEP_MS,
    cells: &[
        (4, 530.0 / 1400.0),
        (5, 350.0 / 1400.0),
        (6, 170.0 / 1400.0),
    ],
    keys: &[(0.0, 0.3), (0.25, 1.0), (0.6, 0.3), (1.0, 0.3)],
    ease: Some(crate::tokens::motion::EASE_IN_OUT),
};

/// Writing: the top line lights cell by cell, then the two cells of the next line, 120 ms
/// apart; each holds, then fades before the line starts again.
const TYPE: Pattern = Pattern {
    ms: TYPE_MS,
    cells: &[
        (1, 400.0 / 1600.0),
        (2, 280.0 / 1600.0),
        (3, 160.0 / 1600.0),
        (7, 40.0 / 1600.0),
        (8, 1520.0 / 1600.0),
    ],
    keys: &[
        (0.0, 0.14),
        (0.08, 1.0),
        (0.5, 1.0),
        (0.6, 0.14),
        (1.0, 0.14),
    ],
    ease: None,
};

impl Pattern {
    fn frame(&self, phase: f32) -> Frame {
        let mut frame = UNLIT;
        for &(cell, lead) in self.cells {
            let local = (phase + lead).rem_euclid(1.0);
            frame[usize::from(cell - 1)] = Some(self.alpha(local));
        }
        frame
    }

    fn alpha(&self, at: f32) -> f32 {
        for pair in self.keys.windows(2) {
            let ((from_at, from), (to_at, to)) = (pair[0], pair[1]);
            if at < to_at {
                let share = (at - from_at) / (to_at - from_at);
                let eased = self.ease.map_or(share, |curve| {
                    crate::tokens::motion::cubic_bezier(curve, share)
                });
                return from + (to - from) * eased;
            }
        }
        self.keys.last().map_or(1.0, |&(_, alpha)| alpha)
    }
}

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

    fn pattern(self) -> Option<&'static Pattern> {
        match self {
            State::Working => Some(&ORBIT),
            State::Waiting => Some(&SWEEP),
            State::Writing => Some(&TYPE),
            State::Idle | State::NeedsYou | State::Review | State::Landed | State::Failed => None,
        }
    }

    /// Whether the mark moves while it is on screen: Working goes round, Waiting sweeps and
    /// Writing types.
    #[must_use]
    pub fn moves(self) -> bool {
        self.pattern().is_some()
    }

    /// The cells the state's motion drives, cells 1 to 9 at indices 0 to 8. A change into this
    /// state gives these cells the motion's opacity at once; see [`crate::morph`].
    #[must_use]
    pub fn moving_cells(self) -> [bool; 9] {
        let mut cells = [false; 9];
        for &(cell, _) in self.pattern().map_or(&[][..], |pattern| pattern.cells) {
            cells[usize::from(cell - 1)] = true;
        }
        cells
    }

    /// How long one cycle of the state's motion takes, if it moves.
    #[must_use]
    pub fn cycle_ms(self) -> Option<u64> {
        self.pattern().map(|pattern| pattern.ms)
    }

    /// The mark at `phase` of its cycle, where 0.0 and 1.0 are the same moment. A state that does
    /// not move is the same at every phase.
    #[must_use]
    pub fn frame(self, phase: f32) -> Frame {
        self.pattern()
            .map_or_else(|| self.still(), |pattern| pattern.frame(phase))
    }

    /// The mark as it stands when motion is reduced: every lit cell full, except Working, which
    /// rests as a comet rather than as its first moving frame. Waiting stands as a dash and
    /// Writing as two lines.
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
    fn the_cells_a_state_moves_are_the_ones_its_motion_drives_on_the_board() {
        let moving = |state: State| -> Vec<u8> {
            (1u8..=9)
                .filter(|&cell| state.moving_cells()[usize::from(cell - 1)])
                .collect()
        };
        assert_eq!(moving(State::Working), [1, 2, 3, 4, 6, 7, 8, 9]);
        assert_eq!(moving(State::Waiting), [4, 5, 6]);
        assert_eq!(moving(State::Writing), [1, 2, 3, 7, 8]);
        for state in State::ALL.into_iter().filter(|state| !state.moves()) {
            assert_eq!(moving(state), [0u8; 0], "{state:?}");
        }
    }

    #[test]
    fn every_moving_state_repeats_every_cycle() {
        for state in [State::Working, State::Waiting, State::Writing] {
            for phase in [0.0, 0.1, 0.37, 0.9] {
                let once = state.frame(phase);
                assert!(same(&once, &state.frame(phase + 1.0)), "{state:?} {phase}");
                assert!(same(&once, &state.frame(phase - 1.0)), "{state:?} {phase}");
            }
        }
    }

    #[test]
    fn only_working_waiting_and_writing_move_and_their_cycles_match_the_board() {
        assert_eq!(State::Working.cycle_ms(), Some(1200));
        assert_eq!(State::Waiting.cycle_ms(), Some(1400));
        assert_eq!(State::Writing.cycle_ms(), Some(1600));
        for state in State::ALL {
            let moving = matches!(state, State::Working | State::Waiting | State::Writing);
            assert_eq!(state.moves(), moving, "{state:?}");
            assert_eq!(state.cycle_ms().is_some(), moving, "{state:?}");
        }
    }

    #[test]
    fn the_sweep_crosses_the_middle_row_left_to_right_180_ms_apart() {
        // Each cell is brightest at its own moment: cell 4, then 5 as the cycle starts, then 6.
        for (cell, peak_ms) in [(4, -180.0), (5, 0.0), (6, 180.0)] {
            let frame = State::Waiting.frame(peak_ms / 1400.0);
            assert!(close(alpha(&frame, cell).unwrap(), 1.0), "cell {cell}");
            for other in [4, 5, 6].into_iter().filter(|&other| other != cell) {
                assert!(
                    alpha(&frame, other).unwrap() < 1.0,
                    "{other} at {cell}'s peak"
                );
            }
        }
        for phase in [0.0, 0.2, 0.55, 0.8] {
            let frame = State::Waiting.frame(phase);
            for cell in [1, 2, 3, 7, 8, 9] {
                assert_eq!(alpha(&frame, cell), None, "cell {cell} at {phase}");
            }
            for cell in [4, 5, 6] {
                let shown = alpha(&frame, cell).unwrap();
                assert!(
                    (0.3 - 1e-4..=1.0 + 1e-4).contains(&shown),
                    "{cell}: {shown}"
                );
            }
        }
    }

    #[test]
    fn the_sweep_eases_in_and_out_between_its_keys() {
        // A quarter of the way from the dim key to the bright one, ease-in-out has covered
        // about 0.129 of the rise, where a linear fade would have covered a quarter.
        let quarter = 0.25 * 0.25;
        let frame = State::Waiting.frame(quarter - 350.0 / 1400.0);
        let shown = alpha(&frame, 5).unwrap();
        assert!((shown - (0.3 + 0.7 * 0.129)).abs() < 0.002, "{shown}");
    }

    #[test]
    fn writing_starts_the_cycle_with_the_top_line_lit_and_the_next_one_starting() {
        let frame = State::Writing.frame(0.0);
        for (cell, want) in [(1, 1.0), (2, 1.0), (3, 1.0), (7, 0.40875), (8, 0.14)] {
            let got = alpha(&frame, cell).unwrap();
            assert!(close(got, want), "cell {cell}: {got}");
        }
        for cell in [4, 5, 6, 9] {
            assert_eq!(alpha(&frame, cell), None, "cell {cell}");
        }
    }

    #[test]
    fn writing_lights_its_cells_in_reading_order_120_ms_apart() {
        let order = [1, 2, 3, 7, 8];
        let full_at = |index: u16| (f32::from(index) * 120.0 - 272.0) / 1600.0;
        for (index, pair) in (0u16..).zip(order.windows(2)) {
            let (cell, next) = (pair[0], pair[1]);
            let now = State::Writing.frame(full_at(index));
            assert!(close(alpha(&now, cell).unwrap(), 1.0), "{cell} full");
            assert!(alpha(&now, next).unwrap() < 0.5, "{next} not yet");
            let later = State::Writing.frame(full_at(index + 1));
            assert!(close(alpha(&later, next).unwrap(), 1.0), "{next} 120 ms on");
        }
    }

    #[test]
    fn waiting_and_writing_stand_fully_lit_when_motion_is_reduced() {
        for state in [State::Waiting, State::Writing] {
            let still = state.still();
            assert!(still.iter().flatten().all(|&a| close(a, 1.0)), "{state:?}");
            assert!(
                !same(&still, &state.frame(0.0)),
                "{state:?} still is not a frame"
            );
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
