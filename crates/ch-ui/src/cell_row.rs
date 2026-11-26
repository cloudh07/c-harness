//! A row of small cells side by side: the context meter, the risk mark on a chip, a trace's
//! folded strip and the composer's mode button.
//!
//! Cells are [`CELL`] px squares [`GAP`] px apart. A lit cell takes the row's [`Tone`]; one cell
//! can also stand out in signal or danger, or blink as the step that is running now. Unlit cells
//! show the text color at [`crate::cells::OFF_ALPHA`], as the nine-cell mark's do.

use crate::Palette;

/// The side of one cell.
pub const CELL: f32 = 4.0;
/// The space between two cells.
pub const GAP: f32 = 2.0;
/// The corner radius of one cell.
pub const RADIUS: f32 = 0.7;

/// One blink of a live cell: full, down to a quarter, back to full.
pub const BLINK_MS: u64 = 1200;
const BLINK_LOW: f32 = 0.25;

/// The context meter has one cell per tenth.
pub const METER_CELLS: u8 = 10;
/// A risk chip and the composer's mode have three cells.
pub const STEP_CELLS: u8 = 3;
/// From this share of the context the meter turns amber and says so.
pub const METER_NEARLY_FULL: u8 = 80;

/// The color a row's lit cells take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// Body text: the context meter.
    Ink,
    /// Muted text: a low risk, a trace strip, the composer's mode.
    Muted,
    /// Amber: a medium risk, a nearly full context.
    Signal,
    /// Red: a high risk.
    Danger,
}

impl Tone {
    #[must_use]
    pub fn color(self, p: &Palette) -> u32 {
        match self {
            Tone::Ink => p.text,
            Tone::Muted => p.text_muted,
            Tone::Signal => p.signal,
            Tone::Danger => p.danger,
        }
    }
}

/// How one cell of a row shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cell {
    Off,
    /// Lit in the row's tone.
    On,
    /// Lit amber whatever the row's tone.
    Signal,
    /// Lit red whatever the row's tone: a failed step.
    Danger,
    /// Lit in body text and blinking: the step running now.
    Live,
}

/// A row of cells and the tone its lit cells take.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub tone: Tone,
    pub cells: Vec<Cell>,
}

impl Row {
    /// The width the row takes.
    #[must_use]
    pub fn width(&self) -> f32 {
        let count = f32::from(u16::try_from(self.cells.len()).unwrap_or(u16::MAX));
        if count == 0.0 {
            return 0.0;
        }
        count * CELL + (count - 1.0) * GAP
    }

    /// Whether a cell blinks, so the row needs the clock.
    #[must_use]
    pub fn moves(&self) -> bool {
        self.cells.contains(&Cell::Live)
    }

    /// The color `cell` shows in this row, or `None` when it is unlit.
    #[must_use]
    pub fn color(&self, cell: Cell, p: &Palette) -> Option<u32> {
        match cell {
            Cell::Off => None,
            Cell::On => Some(self.tone.color(p)),
            Cell::Signal => Some(p.signal),
            Cell::Danger => Some(p.danger),
            Cell::Live => Some(p.text),
        }
    }
}

/// `count` cells in `tone`, the first `lit` of them lit.
fn lit_first(tone: Tone, count: u8, lit: u8) -> Row {
    Row {
        tone,
        cells: (0..count)
            .map(|index| if index < lit { Cell::On } else { Cell::Off })
            .collect(),
    }
}

/// The share of the context in use, `percent`, as ten cells: one per tenth, to the nearest
/// tenth. From [`METER_NEARLY_FULL`] the cells turn amber.
#[must_use]
pub fn meter(percent: u8) -> Row {
    let percent = percent.min(100);
    let tone = if percent >= METER_NEARLY_FULL {
        Tone::Signal
    } else {
        Tone::Ink
    };
    lit_first(tone, METER_CELLS, (percent + 5) / 10)
}

/// The composer's approval mode: three muted cells, one lit per step of what the agent may do
/// before it asks. Asking before every call lights none; asking before edits lights one.
#[must_use]
pub fn mode(lit: u8) -> Row {
    lit_first(Tone::Muted, STEP_CELLS, lit.min(STEP_CELLS))
}

/// The words beside the meter. From [`METER_NEARLY_FULL`] they say so, since amber alone would
/// carry the warning on color.
#[must_use]
pub fn meter_words(percent: u8) -> String {
    let percent = percent.min(100);
    if percent >= METER_NEARLY_FULL {
        format!("{percent}% context, nearly full")
    } else {
        format!("{percent}% context")
    }
}

/// How risky an action the agent asks for is, as a chip shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Risk {
    Low,
    Medium,
    High,
}

impl Risk {
    pub const ALL: [Risk; 3] = [Risk::Low, Risk::Medium, Risk::High];

    /// Three cells, one lit per step of risk, in a tone that rises with it.
    #[must_use]
    pub fn row(self) -> Row {
        let (tone, lit) = match self {
            Risk::Low => (Tone::Muted, 1),
            Risk::Medium => (Tone::Signal, 2),
            Risk::High => (Tone::Danger, 3),
        };
        lit_first(tone, STEP_CELLS, lit)
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Risk::Low => "Low risk",
            Risk::Medium => "Medium risk",
            Risk::High => "High risk",
        }
    }
}

/// One step of a trace, as its folded strip shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Done,
    Failed,
    Running,
    /// Waiting for the person to answer an approval.
    Waiting,
}

/// A folded trace's steps lying down in its header: one muted cell per step, a failed step red,
/// the running one blinking and one waiting on the person amber.
#[must_use]
pub fn strip(steps: &[Step]) -> Row {
    Row {
        tone: Tone::Muted,
        cells: steps
            .iter()
            .map(|step| match step {
                Step::Done => Cell::On,
                Step::Failed => Cell::Danger,
                Step::Running => Cell::Live,
                Step::Waiting => Cell::Signal,
            })
            .collect(),
    }
}

/// A live cell's alpha at `phase` of a blink, where 0.0 and 1.0 are the same moment. It is full
/// at the start, so a blink held still by reduced motion shows the cell fully lit.
#[must_use]
pub fn blink(phase: f32) -> f32 {
    let phase = phase.rem_euclid(1.0);
    BLINK_LOW + (1.0 - BLINK_LOW) * (2.0 * phase - 1.0).abs()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DARK, LIGHT};

    fn lit(row: &Row) -> usize {
        row.cells.iter().filter(|&&cell| cell != Cell::Off).count()
    }

    #[test]
    fn the_meter_lights_one_cell_per_tenth_to_the_nearest_tenth() {
        for (percent, want) in [
            (0, 0),
            (4, 0),
            (5, 1),
            (38, 4),
            (72, 7),
            (79, 8),
            (80, 8),
            (86, 9),
            (95, 10),
            (100, 10),
            (200, 10),
        ] {
            let row = meter(percent);
            assert_eq!(row.cells.len(), 10, "{percent}");
            assert_eq!(lit(&row), want, "{percent}");
            assert!(
                row.cells[..want].iter().all(|&cell| cell == Cell::On),
                "{percent}: lit cells come first"
            );
        }
    }

    #[test]
    fn the_meter_turns_amber_and_says_so_from_eighty_percent() {
        assert_eq!(meter(79).tone, Tone::Ink);
        assert_eq!(meter(80).tone, Tone::Signal);
        assert_eq!(meter_words(38), "38% context");
        assert_eq!(meter_words(79), "79% context");
        assert_eq!(meter_words(80), "80% context, nearly full");
        assert_eq!(meter_words(86), "86% context, nearly full");
    }

    #[test]
    fn risk_lights_one_two_or_three_cells_in_a_rising_tone() {
        let shown: Vec<(Tone, usize, &str)> = Risk::ALL
            .iter()
            .map(|risk| (risk.row().tone, lit(&risk.row()), risk.label()))
            .collect();
        assert_eq!(
            shown,
            [
                (Tone::Muted, 1, "Low risk"),
                (Tone::Signal, 2, "Medium risk"),
                (Tone::Danger, 3, "High risk"),
            ]
        );
        for risk in Risk::ALL {
            assert_eq!(risk.row().cells.len(), 3, "{risk:?}");
        }
    }

    #[test]
    fn the_mode_lights_up_to_three_muted_cells_from_the_left() {
        for (asked, want) in [(0, 0), (1, 1), (3, 3), (9, 3)] {
            let row = mode(asked);
            assert_eq!(row.tone, Tone::Muted, "{asked}");
            assert_eq!(row.cells.len(), 3, "{asked}");
            assert_eq!(lit(&row), want, "{asked}");
            assert!(
                row.cells[..want].iter().all(|&cell| cell == Cell::On),
                "{asked}: lit cells come first"
            );
            assert!(!row.moves(), "{asked}: the mode holds still");
        }
        assert_eq!(
            mode(1),
            Risk::Low.row(),
            "the board draws it as a low risk row"
        );
    }

    #[test]
    fn a_strip_shows_every_step_and_marks_the_failed_and_running_ones() {
        let running = strip(&[Step::Done, Step::Done, Step::Done, Step::Running]);
        assert_eq!(running.tone, Tone::Muted);
        assert_eq!(running.cells, [Cell::On, Cell::On, Cell::On, Cell::Live]);
        assert!(running.moves());

        let failed = strip(&[Step::Done, Step::Done, Step::Failed]);
        assert_eq!(failed.cells, [Cell::On, Cell::On, Cell::Danger]);
        assert!(!failed.moves());

        let waiting = strip(&[Step::Done, Step::Waiting]);
        assert_eq!(waiting.cells, [Cell::On, Cell::Signal]);
        assert!(!waiting.moves(), "a step waiting on the person holds still");

        assert_eq!(lit(&strip(&[Step::Done; 6])), 6);
    }

    #[test]
    fn a_live_cell_blinks_from_full_to_a_quarter_and_back() {
        for (phase, want) in [
            (0.0, 1.0),
            (0.25, 0.625),
            (0.5, 0.25),
            (0.75, 0.625),
            (1.0, 1.0),
        ] {
            assert!(
                (blink(phase) - want).abs() < 1e-5,
                "{phase}: {}",
                blink(phase)
            );
            assert!((blink(phase + 1.0) - want).abs() < 1e-5, "{phase} repeats");
        }
    }

    #[test]
    fn rows_are_as_wide_as_their_cells_and_gaps() {
        assert!((meter(38).width() - 58.0).abs() < 1e-5);
        assert!((Risk::Low.row().width() - 16.0).abs() < 1e-5);
        assert!(strip(&[]).width().abs() < 1e-5);
    }

    #[test]
    fn a_cell_takes_the_row_tone_unless_it_stands_out() {
        for p in [LIGHT, DARK] {
            let row = Risk::High.row();
            assert_eq!(row.color(Cell::Off, &p), None);
            assert_eq!(row.color(Cell::On, &p), Some(p.danger));
            let row = strip(&[Step::Done]);
            assert_eq!(row.color(Cell::On, &p), Some(p.text_muted));
            assert_eq!(row.color(Cell::Danger, &p), Some(p.danger));
            assert_eq!(row.color(Cell::Signal, &p), Some(p.signal));
            assert_eq!(row.color(Cell::Live, &p), Some(p.text));
            assert_eq!(meter(38).color(Cell::On, &p), Some(p.text));
        }
    }
}
