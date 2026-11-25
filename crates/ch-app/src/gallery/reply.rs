//! The reply page: the board's five reply blocks, arriving, arriving inside a code block,
//! complete, stopped and failed mid-reply; then a prompt and its finished reply as the thread's
//! column sets them, with a code block whose header names its file.

use ch_ui::Palette;
use ch_ui::thread::column as thread_column;
use gpui_kit::{Div, ElementId, IntoElement, ParentElement, Stateful, Styled, div, px};

use super::{figure, side, specs};
use crate::reply_rows::{Doing, End, prompt_bubble, reply_view};
use crate::view_model::{Signals, now};
use crate::widgets::eyebrow;

/// The board's width for a reply specimen.
const SPECIMEN: f32 = 440.0;
/// Wide enough for the prompt and the reply to sit as they do in the thread.
const THREAD: f32 = 520.0;
/// The reply the board stops and fails part way through.
const PARTIAL: &str = "The test races the checkpoint writer. `restore()` reads the manifest before";
/// The prompt in the board's frame.
const PROMPT: &str = "The restore test fails one run in five on Windows. Find out why and fix it.";
/// The reply in the board's frame: its words, then the code block that names its file.
const ANSWER: &str = "The test races the checkpoint writer. `restore()` reads the manifest before \
                      the writer has renamed its temporary file into place. The fix waits for the \
                      writer's handle before reading.\n\n\
                      ```crates/ch-app/src/driver/restore.rs\n\
                      pub async fn restore(&self, id: CheckpointId) -> Result<Restored> {\n    \
                      self.writer.settled().await?;   // the rename has landed\n\
                      ```\n";

/// One of the board's reply specimens.
struct Specimen {
    caption: &'static str,
    text: &'static str,
    end: End,
}

/// The line under a reply arriving, as the session screen makes it. Writing has no clock.
fn writing() -> End {
    let line = now(&Signals {
        writing: true,
        ..Signals::default()
    });
    End::Going(Doing::new(line, |since| ElementId::from(since.to_owned())))
}

/// The board's five reply blocks in its order.
fn specimens() -> [Specimen; 5] {
    [
        Specimen {
            caption: "Writing: no cursor glyph in the text, the activity line carries the state",
            text: "The test races the checkpoint writer. `restore()` reads the manifest before \
                   the writer has renamed its temporary",
            end: writing(),
        },
        Specimen {
            caption: "Writing a code block: it is a block from its first line; Copy waits for the \
                      closing fence",
            text: "The fix waits for the writer first:\n```rust\nself.writer.settled().await?;\n\
                   let manifest = Manifest::read(",
            end: writing(),
        },
        Specimen {
            caption: "Complete: selectable text; Copy shows on hover or focus",
            text: "Two changes fix the race:\n\n\
                   - Wait for the writer's handle before reading the manifest.\n\
                   - Name the file in the error when a copy fails.",
            end: End::Complete { held: true },
        },
        Specimen {
            caption: "Stopped: partial text is kept",
            text: PARTIAL,
            end: End::Stopped,
        },
        Specimen {
            caption: "Failed mid-reply: what happened, what is kept, what to do",
            text: PARTIAL,
            end: End::Failed,
        },
    ]
}

pub(super) fn column(id: &'static str, p: Palette, reduce_motion: bool) -> Stateful<Div> {
    side(id, p)
        .child(eyebrow(p, "Reply block"))
        .child(replies(p, reduce_motion))
        .child(eyebrow(p, "In the thread"))
        .child(figure(
            p,
            in_thread(p, reduce_motion),
            "The prompt on the right, then the finished reply; its Copy waits for the pointer",
        ))
}

fn replies(p: Palette, reduce_motion: bool) -> Div {
    (0usize..)
        .zip(specimens())
        .fold(specs(), |line, (i, specimen)| {
            let body = div().w(px(SPECIMEN)).flex().flex_col().child(reply_view(
                ("reply", i),
                p,
                specimen.text,
                specimen.end,
                reduce_motion,
            ));
            line.child(figure(p, body, specimen.caption))
        })
}

/// A prompt and its finished reply, spaced as the thread's column spaces them.
fn in_thread(p: Palette, reduce_motion: bool) -> impl IntoElement {
    div()
        .w(px(THREAD))
        .flex()
        .flex_col()
        .gap(px(thread_column::GAP))
        .child(prompt_bubble("prompt", p, PROMPT))
        .child(reply_view(
            "answer",
            p,
            ANSWER,
            End::Complete { held: false },
            reduce_motion,
        ))
}

#[cfg(test)]
mod tests {
    use ch_ui::cells::State;

    use super::*;
    use crate::view_model::{Block, blocks};

    #[test]
    fn the_replies_are_the_boards_five_in_its_order() {
        let captions: Vec<&str> = specimens().iter().map(|s| s.caption).collect();
        assert_eq!(
            captions,
            [
                "Writing: no cursor glyph in the text, the activity line carries the state",
                "Writing a code block: it is a block from its first line; Copy waits for the \
                 closing fence",
                "Complete: selectable text; Copy shows on hover or focus",
                "Stopped: partial text is kept",
                "Failed mid-reply: what happened, what is kept, what to do",
            ]
        );
        let ends: Vec<End> = specimens().into_iter().map(|s| s.end).collect();
        let writing = End::Going(Doing {
            state: State::Writing,
            words: "Writing".into(),
            elapsed: None,
        });
        assert_eq!(
            ends,
            [
                writing.clone(),
                writing,
                End::Complete { held: true },
                End::Stopped,
                End::Failed,
            ]
        );
    }

    #[test]
    fn the_code_block_arriving_is_open_and_the_frames_names_its_file() {
        let [_, arriving, ..] = specimens();
        match blocks(arriving.text, true).as_slice() {
            [Block::Prose(_), Block::Code(code)] => {
                assert_eq!(code.label, "rust");
                assert!(code.open);
            }
            other => panic!("expected prose then code, got {other:?}"),
        }
        match blocks(ANSWER, false).as_slice() {
            [Block::Prose(_), Block::Code(code)] => {
                assert_eq!(code.label, "crates/ch-app/src/driver/restore.rs");
                assert!(!code.open);
                assert!(code.text.ends_with("// the rename has landed"));
            }
            other => panic!("expected prose then code, got {other:?}"),
        }
    }
}
