//! The thread's measures, from the board: the column, the prompt bubble, the reply and its code
//! blocks, the one-line rows (tool rows, a trace's header and steps, the activity line, settled
//! lines), a tool's output, a thought, a checkpoint marker and the empty thread.
//!
//! A trace hangs a tape of small cells under its header's mark. Each step holds a stretch of the
//! tape with one cell lit at the middle of its line, an open header drops one cell just under its
//! mark, and a thought runs beside unlit cells. The cells keep one [`tape::PITCH`] from the header
//! down through every step and every thought, so the tape reads as one line however the steps
//! fall.

use crate::Palette;
use crate::tokens::{TextStyle, height, layout, radius, space, text};

/// The main column the thread and the composer share.
pub mod column {
    use super::{layout, space};

    pub const WIDTH: f32 = layout::THREAD_MAX;
    /// Between the blocks of the thread.
    pub const GAP: f32 = space::MESSAGE_GAP;
    pub const PAD_TOP: f32 = 16.0;
    pub const PAD_BOTTOM: f32 = 12.0;
    /// Under the composer, to the window's edge.
    pub const DOCK_PAD_BOTTOM: f32 = 16.0;
}

/// The person's prompt, at the right of the column.
pub mod bubble {
    use super::{TextStyle, radius, text};

    pub const MAX_WIDTH: f32 = 560.0;
    pub const PAD_X: f32 = 14.0;
    pub const PAD_Y: f32 = 8.0;
    pub const RADIUS: f32 = radius::CARD;
    pub const TEXT: TextStyle = text::PROSE;
}

/// The agent's reply: paragraphs, lists and code blocks.
pub mod reply {
    use super::{TextStyle, radius, text};

    pub const PAD_X: f32 = 8.0;
    pub const TEXT: TextStyle = text::PROSE;
    /// Inline code: 13 px code type, set one line tall, in a surface box this far beside and
    /// over its words. The prose keeps its own line height around it.
    pub const CODE_SIZE: f32 = 13.0;
    pub const CODE_PAD_X: f32 = 5.0;
    pub const CODE_PAD_Y: f32 = 2.0;
    pub const CODE_RADIUS: f32 = radius::KEY;
    /// From the reply's edge to a list item's text; the bullet hangs in it.
    pub const LIST_INDENT: f32 = 20.0;
    /// Between a paragraph and a code block, and between a reply and the line under it.
    pub const BLOCK_GAP: f32 = 8.0;
    /// Above the Copy button that closes a finished reply.
    pub const FOOT_TOP: f32 = 4.0;

    // Inline code is smaller than the prose, and its padded box stays inside the prose line.
    const _: () = assert!(CODE_SIZE < TEXT.size);
    const _: () = assert!(CODE_PAD_Y * 2.0 + CODE_SIZE <= TEXT.line);
}

/// A fenced code block in a reply: a header with the language and Copy, then the code.
pub mod code_block {
    use super::{TextStyle, radius, text};

    pub const MARGIN_X: f32 = 8.0;
    pub const RADIUS: f32 = radius::CONTROL;
    pub const HEADER: f32 = 32.0;
    pub const HEADER_PAD_LEFT: f32 = 12.0;
    pub const HEADER_PAD_RIGHT: f32 = 4.0;
    pub const HEADER_TEXT: TextStyle = text::MONO_SMALL;
    pub const PAD_TOP: f32 = 2.0;
    pub const PAD_X: f32 = 12.0;
    pub const PAD_BOTTOM: f32 = 12.0;
    pub const TEXT: TextStyle = text::MONO;
}

/// The thread's one-line rows: a tool row, a trace's header and its steps, the activity line and
/// a settled line all share these.
pub mod line {
    use super::{TextStyle, height, radius, space, text};

    pub const HEIGHT: f32 = height::LIST_ROW;
    pub const PAD_X: f32 = space::ROW_PADDING_X;
    pub const RADIUS: f32 = radius::SMALL;
    pub const GAP: f32 = 8.0;
    pub const TEXT: TextStyle = text::ROW;
    /// The result or time at the end of a row.
    pub const OUT: TextStyle = text::META;
    /// The slot at the start of a row: a 16 px icon, or the 11 px mark or tape with
    /// [`MARK_LEFT`] before it and [`MARK_RIGHT`] after it, or the 14 px ring with 1 px either
    /// side.
    pub const SLOT: f32 = 16.0;
    pub const MARK_LEFT: f32 = 2.0;
    pub const MARK_RIGHT: f32 = 3.0;
    /// The fold chevron after a header's or a step's words sits this much closer to them.
    pub const CHEVRON_PULL: f32 = 2.0;
    /// A file or a command named inside a step's sentence.
    pub const CODE: TextStyle = TextStyle {
        size: 12.0,
        line: 12.0,
    };
}

/// A tool's output, unfolded under its row.
pub mod detail {
    use super::{TextStyle, radius, text};

    pub const TOP: f32 = 4.0;
    /// From the row's edge, so the output lines up with the row's words.
    pub const LEFT: f32 = 32.0;
    pub const PAD_X: f32 = 12.0;
    pub const PAD_Y: f32 = 8.0;
    pub const RADIUS: f32 = radius::CONTROL;
    pub const TEXT: TextStyle = text::MONO;
}

/// What the agent thought, unfolded under its step.
pub mod thought {
    use super::TextStyle;

    /// Three tape cells to a line, so the tape keeps its pitch beside the text.
    pub const TEXT: TextStyle = TextStyle {
        size: 12.0,
        line: 21.0,
    };
    pub const PAD_BOTTOM: f32 = 7.0;
}

/// The marker a checkpoint leaves above its prompt.
pub mod checkpoint {
    use super::{TextStyle, height, text};

    pub const HEIGHT: f32 = height::CHECKPOINT;
    pub const PAD_X: f32 = 8.0;
    pub const GAP: f32 = 8.0;
    pub const TEXT: TextStyle = text::META;
    pub const NOTCH: f32 = 4.0;
    pub const NOTCH_RADIUS: f32 = 0.7;
    pub const RULE: f32 = 1.0;
}

/// A session with nothing sent yet.
pub mod empty {
    use super::{TextStyle, radius, text};

    pub const PAD_X: f32 = 24.0;
    pub const PAD_Y: f32 = 28.0;
    pub const GAP: f32 = 12.0;
    pub const RADIUS: f32 = radius::CARD;
    pub const TITLE: TextStyle = text::TITLE;
    pub const DESCRIPTION: TextStyle = text::UI;
    /// The description sits this much closer to the title than the gap.
    pub const DESCRIPTION_PULL: f32 = 8.0;
    pub const KEYS_TOP: f32 = 4.0;
    pub const KEYS_GAP: f32 = 8.0;
    pub const KEYS_TEXT: TextStyle = text::META;
}

/// The tape under a trace's mark, in the row's own coordinates: x from the start of the tape's
/// slot, y from the top of the row.
pub mod tape {
    use super::{Palette, line, thought};

    /// As wide as the nine-cell mark at row size, so its cells hang under the mark's middle
    /// column.
    pub const WIDTH: f32 = 11.0;
    pub const CELL: f32 = 3.0;
    pub const RADIUS: f32 = 0.5;
    /// From the tape's left edge to its cells.
    pub const CELL_LEFT: f32 = 4.0;
    /// From the top of one cell to the top of the next.
    pub const PITCH: f32 = 7.0;
    /// A step's first cell, 1.5 px above its row, so it carries on from the row above.
    pub const FIRST_TOP: f32 = line::HEIGHT / 2.0 - 15.5;
    /// Which of a step's cells is lit: the one on the middle of its line.
    pub const LIT: u16 = 2;
    /// The cells a step holds when the tape goes on below it.
    pub const STEP_CELLS: u16 = 4;
    /// An open header's cell, just under its mark.
    pub const LINK_TOP: f32 = (line::HEIGHT - WIDTH) / 2.0 + WIDTH;
    /// A thought's cells are clipped this far inside its bottom edge, so the next row's first
    /// cell keeps the pitch.
    pub const CLIP_BOTTOM: f32 = 2.0;

    /// The top of a stretch's `n`th cell.
    #[must_use]
    pub fn top(n: u16) -> f32 {
        FIRST_TOP + PITCH * f32::from(n)
    }

    /// The tops of a step's cells. The trace's last step stops at its lit cell, so the tape ends
    /// there.
    #[must_use]
    pub fn step_tops(last: bool) -> Vec<f32> {
        let count = if last { LIT + 1 } else { STEP_CELLS };
        (0..count).map(top).collect()
    }

    /// How tall a thought of `lines` lines stands beside the tape.
    #[must_use]
    pub fn body_height(lines: u16) -> f32 {
        thought::TEXT.line * f32::from(lines) + thought::PAD_BOTTOM
    }

    /// The tops of the unlit cells beside a thought of `lines` lines: every cell that fits above
    /// the clip.
    #[must_use]
    pub fn body_tops(lines: u16) -> Vec<f32> {
        tops_within(body_height(lines))
    }

    /// The tops of every cell that fits above the clip of a stretch `height` px tall. A thought
    /// wraps to as many lines as its width allows, so its tape is cut from the height it lays out
    /// at.
    #[must_use]
    pub fn tops_within(height: f32) -> Vec<f32> {
        let bottom = height - CLIP_BOTTOM;
        (0..=u16::MAX)
            .map(top)
            .take_while(|&t| t + CELL <= bottom)
            .collect()
    }

    /// One row's stretch of the tape.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Stretch {
        /// A step, with its lit cell in `tone`. The trace's last step ends the tape.
        Step { tone: Tone, last: bool },
        /// Beside an unfolded thought: unlit cells down its whole height.
        Thought,
        /// Under an open header's mark: the one cell that joins it to the first step.
        Link,
    }

    impl Stretch {
        /// The tops of this stretch's cells in a row `height` px tall.
        #[must_use]
        pub fn tops(self, height: f32) -> Vec<f32> {
            match self {
                Stretch::Step { last, .. } => step_tops(last),
                Stretch::Thought => tops_within(height),
                Stretch::Link => vec![LINK_TOP],
            }
        }

        /// Which cell is lit and in what tone. Only a step lights one.
        #[must_use]
        pub fn lit(self) -> Option<(usize, Tone)> {
            match self {
                Stretch::Step { tone, .. } => Some((usize::from(LIT), tone)),
                Stretch::Thought | Stretch::Link => None,
            }
        }

        /// Whether the stretch needs the clock.
        #[must_use]
        pub fn blinks(self) -> bool {
            self.lit().is_some_and(|(_, tone)| tone.blinks())
        }
    }

    /// The color a step's lit cell takes. Unlit cells are drawn as the marks draw theirs: body
    /// text at the marks' unlit alpha, so the tape and the mark above it read as one strip.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Tone {
        /// A step that is done.
        Muted,
        /// The step running now: body text, blinking.
        Live,
        /// The step that waits on the person.
        Hot,
        /// A step that failed.
        Bad,
    }

    impl Tone {
        #[must_use]
        pub fn lit(self, p: &Palette) -> u32 {
            match self {
                Tone::Muted => p.text_muted,
                Tone::Live => p.text,
                Tone::Hot => p.signal,
                Tone::Bad => p.danger,
            }
        }

        /// Whether the lit cell blinks, so the tape needs the clock.
        #[must_use]
        pub fn blinks(self) -> bool {
            self == Tone::Live
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cells::ROW;
    use crate::{DARK, LIGHT};

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-5
    }

    #[test]
    fn inline_code_takes_the_key_radius_and_a_box_wider_than_tall() {
        assert!(close(reply::CODE_RADIUS, radius::KEY));
        assert!(close(reply::CODE_PAD_X, 5.0));
        assert!(close(reply::CODE_PAD_Y, 2.0));
        assert!(close(reply::CODE_SIZE, 13.0));
    }

    #[test]
    fn the_tape_hangs_under_the_middle_of_the_mark() {
        assert!(close(tape::WIDTH, ROW.side()));
        assert!(close(tape::CELL, ROW.cell));
        // The middle column of the mark is one cell and one gap in.
        assert!(close(tape::CELL_LEFT, ROW.cell + ROW.gap));
        let cell_middle = tape::CELL_LEFT + tape::CELL / 2.0;
        assert!(close(cell_middle, ROW.side() / 2.0));
        // The tape and the mark both fill the row's 16 px slot.
        assert!(close(
            line::MARK_LEFT + tape::WIDTH + line::MARK_RIGHT,
            line::SLOT
        ));
    }

    #[test]
    fn a_steps_lit_cell_sits_on_the_middle_of_its_line() {
        let tops = tape::step_tops(false);
        let lit = tops[usize::from(tape::LIT)];
        assert!(close(lit + tape::CELL / 2.0, line::HEIGHT / 2.0));
        assert_eq!(tops, [-1.5, 5.5, 12.5, 19.5]);
    }

    #[test]
    fn the_last_step_ends_the_tape_at_its_lit_cell() {
        assert_eq!(tape::step_tops(true), [-1.5, 5.5, 12.5]);
    }

    #[test]
    fn the_pitch_holds_from_the_header_through_every_step() {
        // The header's link cell, then the first step's first cell one row lower.
        assert!(close(tape::LINK_TOP, 19.5));
        assert!(close(
            line::HEIGHT + tape::top(0) - tape::LINK_TOP,
            tape::PITCH
        ));
        // A step's last cell, then the next step's first.
        let last = tape::step_tops(false)[3];
        assert!(close(line::HEIGHT + tape::top(0) - last, tape::PITCH));
    }

    #[test]
    fn a_thought_keeps_three_cells_to_a_line_and_the_pitch_past_it() {
        for lines in 1..=6u16 {
            let tops = tape::body_tops(lines);
            assert_eq!(tops.len(), usize::from(3 * lines + 1), "{lines} lines");
            let last = tops[tops.len() - 1];
            let next = tape::body_height(lines) + tape::top(0);
            assert!(close(next - last, tape::PITCH), "{lines} lines");
        }
        assert!(close(tape::body_height(1), 28.0));
    }

    #[test]
    fn only_a_running_step_blinks() {
        use tape::Tone;
        let blinking: Vec<Tone> = [Tone::Muted, Tone::Live, Tone::Hot, Tone::Bad]
            .into_iter()
            .filter(|tone| tone.blinks())
            .collect();
        assert_eq!(blinking, [Tone::Live]);
    }

    #[test]
    fn a_link_is_one_cell_under_the_mark() {
        let tops = tape::Stretch::Link.tops(line::HEIGHT);
        assert_eq!(tops.len(), 1);
        assert!(close(tops[0], tape::LINK_TOP));
        assert_eq!(tape::Stretch::Link.lit(), None);
    }

    #[test]
    fn a_thought_stretch_cuts_its_cells_from_the_height_it_lays_out_at() {
        for lines in 1..=6u16 {
            let height = tape::body_height(lines);
            assert_eq!(
                tape::Stretch::Thought.tops(height),
                tape::body_tops(lines),
                "{lines} lines"
            );
        }
        assert_eq!(tape::Stretch::Thought.lit(), None);
    }

    #[test]
    fn a_step_stretch_lights_the_cell_on_its_line_and_only_live_blinks() {
        use tape::{Stretch, Tone};
        for tone in [Tone::Muted, Tone::Live, Tone::Hot, Tone::Bad] {
            for last in [false, true] {
                let step = Stretch::Step { tone, last };
                assert_eq!(step.tops(line::HEIGHT), tape::step_tops(last));
                assert_eq!(step.lit(), Some((usize::from(tape::LIT), tone)));
                assert_eq!(step.blinks(), tone == Tone::Live);
            }
        }
        assert!(!Stretch::Thought.blinks());
        assert!(!Stretch::Link.blinks());
    }

    #[test]
    fn a_lit_cell_takes_its_steps_color_in_both_themes() {
        use tape::Tone;
        for p in [DARK, LIGHT] {
            assert_eq!(Tone::Muted.lit(&p), p.text_muted);
            assert_eq!(Tone::Live.lit(&p), p.text);
            assert_eq!(Tone::Hot.lit(&p), p.signal);
            assert_eq!(Tone::Bad.lit(&p), p.danger);
        }
    }

    #[test]
    fn thread_gaps_stay_on_the_spacing_scale() {
        for gap in [
            column::GAP,
            line::GAP,
            reply::BLOCK_GAP,
            checkpoint::GAP,
            empty::GAP,
            empty::KEYS_GAP,
        ] {
            assert!(space::SCALE.contains(&gap), "{gap} is off the scale");
        }
    }

    #[test]
    fn thread_text_never_sets_a_line_under_its_size() {
        for style in [line::CODE, thought::TEXT] {
            assert!(style.line >= style.size);
        }
    }

    #[test]
    fn the_column_is_the_layout_width() {
        assert!(close(column::WIDTH, 720.0));
        assert!(close(bubble::MAX_WIDTH, 560.0));
    }
}
