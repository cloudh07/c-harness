//! The question page: the board's question card as a list, a yes or no and a typed answer, each
//! before and after the person acts on it, and the lines a card leaves once it is answered.
//! The cards are drawn by the session's own code; only the field is a still stand-in.

use ch_core::{QuestionAnswer, QuestionKind, QuestionRequest};
use ch_ui::Palette;
use gpui_kit::base::Button;
use gpui_kit::{Div, IntoElement, ParentElement, Stateful, Styled, div, px, rgb};
use serde_json::{Value, json};

use super::composer::typed;
use super::{figure, side, specs};
use crate::question_card::{Act, Face, card_face, focused, placeholder_of, settled_line};
use crate::thread_rows::settled;
use crate::widgets::eyebrow;

/// The card's own width, so it sits as it does in the thread's column.
const SPECIMEN: f32 = 440.0;
/// The time the board's settled lines were answered at.
const AT: &str = "14:02";
/// What a masked field shows for the passphrase typed so far.
const MASKED: &str = "••••••••••";

/// What the person has done on a specimen's card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Done {
    /// Nothing picked or typed yet.
    Nothing,
    /// The option at this index picked, and the keyboard is on the card.
    Picked(usize),
    /// Words typed into the field, and `focused` says whether it still has focus.
    Typed { words: &'static str, focused: bool },
}

/// One of the board's cards: what it shows the state as, omp's frame, and what was done on it.
struct Specimen {
    caption: &'static str,
    frame: Value,
    done: Done,
}

/// The board's cards in its order.
fn specimens() -> [Specimen; 6] {
    let list = json!({
        "method": "select",
        "title": "Which database should the cache use?",
        "options": ["SQLite", "Postgres", "Keep it in memory"],
        "optionDetails": [
            {"description": "One file next to the session data"},
            {"description": "Needs a server running"},
        ],
    });
    let name = json!({"method": "editor", "title": "What should the branch be called?"});
    [
        Specimen {
            caption: "A list: nothing is picked, so Send waits; 1 to 3 pick from the keyboard",
            frame: list.clone(),
            done: Done::Nothing,
        },
        Specimen {
            caption: "Picked, with the keyboard on the card: the radio fills and Enter sends",
            frame: list,
            done: Done::Picked(0),
        },
        Specimen {
            caption: "Yes or no: Answer yes is the primary answer",
            frame: json!({
                "method": "confirm",
                "title": "Drop the old cache table?",
                "message": "Nothing reads it since the move to SQLite.",
            }),
            done: Done::Nothing,
        },
        Specimen {
            caption: "A typed answer: the field asks, and Send waits for words",
            frame: name.clone(),
            done: Done::Nothing,
        },
        Specimen {
            caption: "Typed and focused: the field's edge darkens; Enter sends, Shift+Enter adds a \
                      line",
            frame: name,
            done: Done::Typed {
                words: "fix/cache-store",
                focused: true,
            },
        },
        Specimen {
            caption: "A secret: hidden as it is typed and kept out of the session record",
            frame: json!({
                "method": "input",
                "title": "Enter the passphrase for the signing key",
                "secret": true,
            }),
            done: Done::Typed {
                words: MASKED,
                focused: false,
            },
        },
    ]
}

/// The request a specimen stands for, read the way a live session reads omp's frame.
fn request(index: usize, frame: &Value) -> Option<QuestionRequest> {
    let mut full = json!({
        "type": "extension_ui_request",
        "id": format!("specimen-{index}"),
    });
    if let (Some(full), Some(rest)) = (full.as_object_mut(), frame.as_object()) {
        full.extend(rest.clone());
    }
    QuestionRequest::parse(&full)
}

/// Buttons and rows on this page are left as they are drawn: nothing to answer.
fn shown(button: Button, _: Act) -> Button {
    button
}

fn row(row: Stateful<Div>, _: usize) -> Stateful<Div> {
    row
}

pub(super) fn column(id: &'static str, p: Palette, reduce_motion: bool) -> Stateful<Div> {
    side(id, p)
        .child(eyebrow(p, "Question card"))
        .child(cards(p, reduce_motion))
        .child(eyebrow(p, "Answered"))
        .child(answers(p))
}

fn cards(p: Palette, reduce_motion: bool) -> Div {
    (0usize..)
        .zip(specimens())
        .filter_map(|(i, specimen)| Some((request(i, &specimen.frame)?, specimen)))
        .fold(specs(), |line, (request, specimen)| {
            let body = div()
                .w(px(SPECIMEN))
                .child(card(p, &request, specimen.done, reduce_motion));
            line.child(figure(p, body, specimen.caption))
        })
}

/// The session's card for `request`, as it stands once `done` happened on it.
fn card(p: Palette, request: &QuestionRequest, done: Done, reduce_motion: bool) -> Div {
    let field = match (request.kind(), done) {
        (QuestionKind::Text { .. }, Done::Typed { words, .. }) => {
            Some(typed(p, words).into_any_element())
        }
        (QuestionKind::Text { .. }, Done::Nothing | Done::Picked(_)) => Some(
            div()
                .text_color(rgb(p.text_faint))
                .child(placeholder_of(request))
                .into_any_element(),
        ),
        (QuestionKind::Choose(_) | QuestionKind::Confirm { .. }, _) => None,
    };
    let face = Face {
        picked: match done {
            Done::Picked(at) => Some(at),
            Done::Nothing | Done::Typed { .. } => None,
        },
        can_send: done != Done::Nothing,
        field,
        field_focused: matches!(done, Done::Typed { focused: true, .. }),
        reduce_motion,
    };
    let face = card_face(p, request, face, &shown, &row);
    match done {
        Done::Picked(_) => face.shadow(focused(p)),
        Done::Nothing | Done::Typed { .. } => face,
    }
}

/// The lines a card leaves in the thread once it is answered or skipped.
fn answers(p: Palette) -> Div {
    let [list, _, confirm, name, ..] = specimens().map(|s| s.frame);
    let line = |index: usize, frame: &Value, answer: QuestionAnswer, caption: &'static str| {
        let request = request(index, frame)?;
        let (glyph, words) = settled_line(&request, &answer, AT);
        Some(figure(p, settled(p, glyph, words), caption))
    };
    let lines = [
        line(0, &list, QuestionAnswer::Pick(1), "Picked an option"),
        line(2, &confirm, QuestionAnswer::Yes, "Answered yes"),
        line(2, &confirm, QuestionAnswer::No, "Answered no"),
        line(
            3,
            &name,
            QuestionAnswer::Text("fix/cache-store".into()),
            "Typed: the words stay out of the line",
        ),
        line(0, &list, QuestionAnswer::Skip, "Skipped"),
    ];
    specs().children(lines.into_iter().flatten())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_specimen_reads_as_a_question_of_the_kind_it_shows() {
        let read: Vec<_> = (0usize..)
            .zip(specimens())
            .filter_map(|(i, s)| request(i, &s.frame))
            .collect();
        let kinds: Vec<&str> = read
            .iter()
            .map(|r| match r.kind() {
                QuestionKind::Choose(_) => "list",
                QuestionKind::Confirm { .. } => "yes or no",
                QuestionKind::Text { secret: false, .. } => "text",
                QuestionKind::Text { secret: true, .. } => "secret",
            })
            .collect();
        assert_eq!(
            kinds,
            ["list", "list", "yes or no", "text", "text", "secret"]
        );
    }
}
