//! The thread's lines page: the checkpoint marker at rest, with Restore under the pointer, while
//! it is restored and once it has been, then the tool row running, through and failed with the
//! words the core gives today, and the two target sentences that name the command.

use ch_ui::{Palette, tokens};
use gpui_kit::{Div, IntoElement, ParentElement, SharedString, Stateful, Styled, div, px};

use super::{core_figure, figure, side, specs};
use crate::assets::{Icon, tool_icon};
use crate::button_look::{Shown, Tone};
use crate::thread_rows::{
    Lead, Out, RESTORE, checkpoint_marker, restore_button, restoring_marker, settled, tool_detail,
    tool_row,
};
use crate::view_model::Action;
use crate::widgets::{eyebrow, held_button};

/// The board's two specimen widths for the thread's lines.
const NARROW: f32 = 360.0;
const WIDE: f32 = 440.0;
/// The checkpoint every marker specimen names.
const CHECKPOINT: u32 = 2;
/// The sentence the core writes once checkpoint 2 is back. The core keeps it to itself, so the
/// page writes it out; a test holds the two together in shape.
const RESTORED: &str = "The working tree is back at checkpoint 2.";
/// The checkpoint specimens' captions, in the board's order.
const CHECKPOINT_CAPTIONS: [&str; 4] = [
    "At rest, above its prompt",
    "Hover on Restore",
    "Restoring: the ring takes the place of the notch",
    "Restored: the sentence the core writes today",
];
/// The command the target sentences name.
const COMMAND: &str = "cargo test -p ch-app restore";
/// What the failed run unfolds under its row.
const FAILED_OUTPUT: [&str; 3] = [
    "test restore::moves_thread_back ... FAILED",
    "test restore::keeps_newer_files ... FAILED",
    "test result: FAILED. 12 passed; 2 failed",
];

/// One of the board's tool row specimens.
struct Tool {
    caption: &'static str,
    width: f32,
    lead: Lead,
    words: &'static str,
    code: Option<&'static str>,
    out: Out,
    /// The output under the row, when it is open.
    open: &'static [&'static str],
    /// The sentence names a command, which the core does not report yet.
    waits_for_core: bool,
}

/// The board's five tool rows in its order. The first three say what today's data can say.
fn tools() -> [Tool; 5] {
    let shell = Action::of("bash");
    let edit = Action::of("edit");
    let ran =
        |caption: &'static str, width: f32, lead: Lead, out: Out, open: &'static [&'static str]| {
            Tool {
                caption,
                width,
                lead,
                words: "Ran",
                code: Some(COMMAND),
                out,
                open,
                waits_for_core: true,
            }
        };
    [
        Tool {
            caption: "Running, with today's data",
            width: NARROW,
            lead: Lead::Running,
            words: shell.doing(),
            code: None,
            out: Out::Text("0:12".into()),
            open: &[],
            waits_for_core: false,
        },
        Tool {
            caption: "Succeeded, with today's data",
            width: NARROW,
            lead: Lead::Icon(tool_icon(shell.group())),
            words: shell.done(),
            code: None,
            out: Out::Done,
            open: &[],
            waits_for_core: false,
        },
        Tool {
            caption: "Failed, with today's data",
            width: NARROW,
            lead: Lead::Icon(tool_icon(edit.group())),
            words: edit.tried(),
            code: None,
            out: Out::Failed {
                words: "Failed".into(),
                tail: None,
            },
            open: &[],
            waits_for_core: false,
        },
        ran(
            "Target sentence",
            NARROW,
            Lead::Icon(tool_icon(shell.group())),
            Out::Text("14 passed · 31s".into()),
            &[],
        ),
        ran(
            "Failed and open: the output unfolds below",
            WIDE,
            Lead::Icon(Icon::ChevronDown),
            Out::Failed {
                words: "2 failed".into(),
                tail: Some("· 29s".into()),
            },
            &FAILED_OUTPUT,
        ),
    ]
}

pub(super) fn column(id: &'static str, p: Palette, reduce_motion: bool) -> Stateful<Div> {
    side(id, p)
        .child(eyebrow(p, "Checkpoint marker"))
        .child(checkpoints(p, reduce_motion))
        .child(eyebrow(p, "Tool row"))
        .child(tool_rows(p, reduce_motion))
}

/// A box `width` px wide that stretches its lines across, as the thread's column does.
fn wide(width: f32, body: impl IntoElement) -> Div {
    div().w(px(width)).flex().flex_col().child(body)
}

fn checkpoints(p: Palette, reduce_motion: bool) -> Div {
    let hovered = held_button(
        p,
        "restore-hover",
        RESTORE,
        Tone::Ghost,
        tokens::button::SMALL,
        Shown::Hover,
    );
    let bodies = [
        checkpoint_marker(p, CHECKPOINT, restore_button(p, "restore", true)),
        checkpoint_marker(p, CHECKPOINT, hovered),
        restoring_marker("restoring", p, CHECKPOINT, reduce_motion),
        settled(p, Icon::Undo, RESTORED),
    ];
    bodies
        .into_iter()
        .zip(CHECKPOINT_CAPTIONS)
        .fold(specs(), |line, (body, text)| {
            line.child(figure(p, wide(WIDE, body), text))
        })
}

fn tool_rows(p: Palette, reduce_motion: bool) -> Div {
    (0usize..).zip(tools()).fold(specs(), |line, (i, tool)| {
        let row = tool_row(
            ("tool", i),
            p,
            tool.lead,
            tool.words,
            tool.code.map(SharedString::from),
            tool.out,
            reduce_motion,
        );
        let body = wide(tool.width, row).children(
            (!tool.open.is_empty())
                .then(|| tool_detail(("tool-detail", i), p, tool.open.iter().copied())),
        );
        if tool.waits_for_core {
            line.child(core_figure(p, body, tool.caption))
        } else {
            line.child(figure(p, body, tool.caption))
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_checkpoint_specimens_are_the_boards_four_in_its_order() {
        assert_eq!(
            CHECKPOINT_CAPTIONS,
            [
                "At rest, above its prompt",
                "Hover on Restore",
                "Restoring: the ring takes the place of the notch",
                "Restored: the sentence the core writes today",
            ]
        );
    }

    #[test]
    fn the_restored_line_has_the_shape_of_the_cores_sentence() {
        assert_eq!(
            RESTORED,
            format!("The working tree is back at checkpoint {CHECKPOINT}.")
        );
    }

    #[test]
    fn the_tool_rows_are_the_boards_five_in_its_order() {
        let captions = tools().map(|tool| tool.caption);
        assert_eq!(
            captions,
            [
                "Running, with today's data",
                "Succeeded, with today's data",
                "Failed, with today's data",
                "Target sentence",
                "Failed and open: the output unfolds below",
            ]
        );
    }

    #[test]
    fn todays_rows_use_the_tool_words_and_only_the_targets_wait_for_the_core() {
        let tools = tools();
        let words = tools.each_ref().map(|tool| tool.words);
        assert_eq!(
            words,
            [
                "Running a shell command",
                "Ran a shell command",
                "Edit a file",
                "Ran",
                "Ran",
            ]
        );
        let waiting = tools.each_ref().map(|tool| tool.waits_for_core);
        assert_eq!(waiting, [false, false, false, true, true]);
        assert!(
            tools
                .iter()
                .all(|tool| tool.code.is_some() == tool.waits_for_core)
        );
    }

    #[test]
    fn only_the_open_row_unfolds_its_output_and_it_is_wide() {
        for tool in tools() {
            let open = tool.lead == Lead::Icon(Icon::ChevronDown);
            assert_eq!(!tool.open.is_empty(), open, "{}", tool.caption);
            let width = if open { WIDE } else { NARROW };
            assert!(
                (tool.width - width).abs() < f32::EPSILON,
                "{}",
                tool.caption
            );
        }
    }

    #[test]
    fn a_failure_keeps_its_time_apart_from_its_count() {
        let tools = tools();
        assert_eq!(
            tools[4].out,
            Out::Failed {
                words: "2 failed".into(),
                tail: Some("· 29s".into()),
            }
        );
        assert_eq!(tools[1].out, Out::Done);
    }
}
