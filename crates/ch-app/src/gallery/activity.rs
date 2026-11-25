//! The activity page: the line a turn in flight shows at the foot of the thread, in each state
//! the board draws, then the card a new session opens on.

use ch_ui::Palette;
use ch_ui::cells::State;
use gpui_kit::{Div, ParentElement, SharedString, Stateful, Styled, div, px};

use super::{core_figure, figure, side, specs};
use crate::thread_rows::{Elapsed, activity, empty_thread};
use crate::widgets::eyebrow;

/// The empty thread's specimen width.
const EMPTY_WIDTH: f32 = 440.0;
const EMPTY_CAPTION: &str = "A new session, before the first prompt";

/// One of the board's activity lines.
struct Line {
    caption: &'static str,
    state: State,
    words: &'static str,
    elapsed: Option<&'static str>,
    /// The core cannot tell this state apart yet.
    waits_for_core: bool,
}

impl Line {
    const fn new(
        caption: &'static str,
        state: State,
        words: &'static str,
        elapsed: Option<&'static str>,
    ) -> Self {
        Self {
            caption,
            state,
            words,
            elapsed,
            waits_for_core: false,
        }
    }
}

/// The board's seven activity lines in its order.
const LINES: [Line; 7] = [
    Line::new(
        "Sent, nothing heard yet",
        State::Waiting,
        "Waiting for the first reply",
        Some("0:04"),
    ),
    Line::new(
        "First reply is late",
        State::Waiting,
        "Still waiting. This is taking longer than usual",
        Some("0:47"),
    ),
    Line::new(
        "A tool is running",
        State::Working,
        "Running a shell command",
        Some("0:12"),
    ),
    Line::new("Reply text is arriving", State::Writing, "Writing", None),
    Line::new(
        "Retry, with the real count",
        State::Waiting,
        "Retrying, attempt 2 of 3. The provider is overloaded",
        None,
    ),
    Line::new(
        "Held on an approval: all nine cells, still",
        State::NeedsYou,
        "Waiting for your answer",
        Some("0:08"),
    ),
    Line {
        waits_for_core: true,
        ..Line::new("Thinking", State::Working, "Thinking", Some("0:06"))
    },
];

pub(super) fn column(id: &'static str, p: Palette, reduce_motion: bool) -> Stateful<Div> {
    side(id, p)
        .child(eyebrow(p, "Activity"))
        .child(lines(p, reduce_motion))
        .child(eyebrow(p, "Empty thread"))
        .child(figure(
            p,
            div()
                .w(px(EMPTY_WIDTH))
                .child(empty_thread("empty", p, reduce_motion)),
            EMPTY_CAPTION,
        ))
}

fn lines(p: Palette, reduce_motion: bool) -> Div {
    (0usize..).zip(&LINES).fold(specs(), |all, (i, line)| {
        let row = activity(
            ("activity", i),
            p,
            line.state,
            line.words,
            line.elapsed
                .map(|time| Elapsed::Fixed(SharedString::from(time))),
            reduce_motion,
        );
        if line.waits_for_core {
            all.child(core_figure(p, row, line.caption))
        } else {
            all.child(figure(p, row, line.caption))
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view_model::Action;

    #[test]
    fn the_lines_are_the_boards_seven_in_its_order() {
        let captions = LINES.each_ref().map(|line| line.caption);
        assert_eq!(
            captions,
            [
                "Sent, nothing heard yet",
                "First reply is late",
                "A tool is running",
                "Reply text is arriving",
                "Retry, with the real count",
                "Held on an approval: all nine cells, still",
                "Thinking",
            ]
        );
    }

    #[test]
    fn each_line_takes_the_mark_the_board_gives_it() {
        let states = LINES.each_ref().map(|line| line.state);
        assert_eq!(
            states,
            [
                State::Waiting,
                State::Waiting,
                State::Working,
                State::Writing,
                State::Waiting,
                State::NeedsYou,
                State::Working,
            ]
        );
    }

    #[test]
    fn writing_and_retrying_show_no_time_and_only_thinking_waits_for_the_core() {
        let untimed: Vec<&str> = LINES
            .iter()
            .filter(|line| line.elapsed.is_none())
            .map(|line| line.caption)
            .collect();
        assert_eq!(
            untimed,
            ["Reply text is arriving", "Retry, with the real count"]
        );
        let waiting: Vec<&str> = LINES
            .iter()
            .filter(|line| line.waits_for_core)
            .map(|line| line.caption)
            .collect();
        assert_eq!(waiting, ["Thinking"]);
    }

    #[test]
    fn a_running_tool_reads_as_its_row_does() {
        assert_eq!(LINES[2].words, Action::of("bash").doing());
    }
}
