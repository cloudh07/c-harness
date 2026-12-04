//! omp's `ask` on the question card: each question under its header, its options, and a field
//! for words of the person's own, all sent together with one Send.
//!
//! A question that takes one answer marks its options with radios: a pick replaces the last one
//! and clears typed words, and typing clears the pick, so it never holds two. A question that
//! takes several marks them with checkboxes, and typed words go with the picks. When there is one
//! question the card's title is that question, and its first nine options take number keys.

use std::collections::BTreeSet;

use ch_core::{AskAnswer, AskItem};
use ch_ui::{Palette, tokens};
use gpui_kit::base::Textarea;
use gpui_kit::base::input::TextareaState;
use gpui_kit::{
    AnyElement, App, AppContext, Context, Div, Entity, IntoElement, ParentElement, Stateful,
    Styled, Subscription, Window, div, px, rgb,
};

use super::{FIELD_ROWS, KEYED, TYPE_ANSWER, field_box, listen, mark, option_list, row_frame};
use crate::parts::{chip, kbd};
use crate::session_view::SessionView;
use crate::thread_rows::typed;
use crate::widgets::eyebrow;

/// Between one question and the next, and between a question's parts.
const QUESTION_GAP: f32 = 16.0;
const PART_GAP: f32 = 8.0;

const RECOMMENDED: &str = "Recommended";
const OWN_ANSWER: &str = "Or type your own answer";
const ADD_ANSWER: &str = "Add an answer of your own";

/// What the card shows of one question's answer so far.
pub struct Asked {
    /// The options picked.
    pub picked: BTreeSet<usize>,
    /// The field for typed words.
    pub field: Option<AnyElement>,
    /// Whether the field has focus, so its edge shows it.
    pub focused: bool,
}

/// What an empty field says under `item`: the field is the whole answer when there are no
/// options, the other answer when one is wanted, and an extra one when several are.
pub fn placeholder(item: &AskItem) -> &'static str {
    if item.options.is_empty() {
        TYPE_ANSWER
    } else if item.multi {
        ADD_ANSWER
    } else {
        OWN_ANSWER
    }
}

/// The questions of `items` as `asked` has them, their options made to pick by `on_row`.
pub(super) fn questions(
    p: Palette,
    id: &str,
    items: &[AskItem],
    asked: Vec<Asked>,
    on_row: &impl Fn(Stateful<Div>, usize, usize) -> Stateful<Div>,
) -> Div {
    let lone = items.len() == 1;
    let blocks = items
        .iter()
        .zip(asked)
        .enumerate()
        .map(|(at, (item, asked))| question(p, (id, at), item, asked, lone, on_row));
    div()
        .flex()
        .flex_col()
        .gap(px(QUESTION_GAP))
        .children(blocks)
}

/// Question `at` of dialog `id`: its header, its words unless the title already says them, its
/// options and its field.
fn question(
    p: Palette,
    (id, at): (&str, usize),
    item: &AskItem,
    asked: Asked,
    lone: bool,
    on_row: &impl Fn(Stateful<Div>, usize, usize) -> Stateful<Div>,
) -> Div {
    let header = item.header.clone().map(|header| eyebrow(p, header));
    let words = (!lone).then(|| {
        typed(div(), tokens::text::UI)
            .text_color(rgb(p.text))
            .child(item.question.clone())
    });
    let rows = item.options.iter().enumerate().map(|(option, choice)| {
        let picked = asked.picked.contains(&option);
        let recommended = (item.recommended == Some(option)).then(|| chip(p, None, RECOMMENDED));
        let key = (lone && option < KEYED).then(|| kbd(p, (option + 1).to_string()));
        let row = row_frame(
            p,
            format!("question-option-{id}-{at}-{option}"),
            option,
            picked,
        )
        .child(mark(p, picked, item.multi))
        .child(super::row_words(p, choice))
        .children(recommended)
        .children(key);
        on_row(row, at, option)
    });
    let list = (!item.options.is_empty()).then(|| option_list(p, rows));
    let field = asked
        .field
        .map(|field| field_box(p, field, false, asked.focused));
    div()
        .flex()
        .flex_col()
        .gap(px(PART_GAP))
        .children(header)
        .children(words)
        .children(list)
        .children(field)
}

/// One question's answer as the person leaves it, kept between frames.
pub(super) struct Slot {
    multi: bool,
    picked: BTreeSet<usize>,
    field: Entity<TextareaState>,
    focused: bool,
    _subscription: Subscription,
}

impl Slot {
    /// An empty answer to `item`, question `at` of dialog `id`.
    pub(super) fn new(
        item: &AskItem,
        (id, at): (&str, usize),
        window: &mut Window,
        cx: &mut Context<SessionView>,
    ) -> Self {
        let field = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(placeholder(item))
                .auto_grow(1, FIELD_ROWS)
                .submit_on_enter(true)
        });
        let subscription = listen(&field, id, at, window, cx);
        Self {
            multi: item.multi,
            picked: BTreeSet::new(),
            field,
            focused: false,
            _subscription: subscription,
        }
    }

    /// Picks option `at`. With one answer it replaces the last pick and clears typed words; with
    /// several it turns the option on or off.
    pub(super) fn pick(&mut self, at: usize, window: &mut Window, cx: &mut App) {
        if self.multi {
            toggle(&mut self.picked, at);
            return;
        }
        self.picked = BTreeSet::from([at]);
        if !self.field.read(cx).value().is_empty() {
            self.field
                .update(cx, |state, cx| state.set_value("", window, cx));
        }
    }

    /// Words typed where one answer is wanted take the place of the pick.
    pub(super) fn note_typed(&mut self, cx: &App) {
        if !self.multi && !self.field.read(cx).value().trim().is_empty() {
            self.picked.clear();
        }
    }

    pub(super) fn note_focus(&mut self, focused: bool) {
        self.focused = focused;
    }

    pub(super) fn answer(&self, cx: &App) -> AskAnswer {
        AskAnswer {
            picked: self.picked.clone(),
            typed: self.field.read(cx).value().to_string(),
        }
    }

    pub(super) fn asked(&self) -> Asked {
        Asked {
            picked: self.picked.clone(),
            field: Some(Textarea::new(&self.field).into_any_element()),
            focused: self.focused,
        }
    }
}

/// Turns `at` on in `picked`, or off when it was on.
fn toggle(picked: &mut BTreeSet<usize>, at: usize) {
    if !picked.remove(&at) {
        picked.insert(at);
    }
}

/// The words the line an answered `ask` leaves names: the options picked, when one question
/// was asked and nothing was typed for it. Typed words are never repeated.
pub(super) fn named(items: &[AskItem], answers: &[AskAnswer]) -> Option<String> {
    let ([item], [answer]) = (items, answers) else {
        return None;
    };
    if !answer.typed.trim().is_empty() || answer.picked.is_empty() {
        return None;
    }
    let labels = answer
        .picked
        .iter()
        .map(|at| item.options.get(*at).map(|option| option.label.as_str()))
        .collect::<Option<Vec<_>>>()?;
    Some(labels.join(", "))
}

#[cfg(test)]
mod tests {
    use ch_core::{QuestionKind, QuestionRequest};
    use serde_json::{Value, json};

    use super::*;

    fn ask(questions: &Value) -> QuestionRequest {
        QuestionRequest::parse(&json!({
            "type": "extension_ui_request",
            "method": "ask",
            "id": "ui_1",
            "questions": questions,
        }))
        .expect("an ask")
    }

    fn items(request: &QuestionRequest) -> &[AskItem] {
        match request.kind() {
            QuestionKind::Ask(items) => items,
            other => panic!("not an ask: {other:?}"),
        }
    }

    fn answer(picked: &[usize], typed: &str) -> AskAnswer {
        AskAnswer {
            picked: picked.iter().copied().collect(),
            typed: typed.into(),
        }
    }

    fn lone(multi: bool) -> QuestionRequest {
        ask(
            &json!([{"id": "db", "question": "Which database?", "multi": multi,
            "options": [{"label": "SQLite"}, {"label": "Postgres"}, {"label": "Memory"}]}]),
        )
    }

    #[test]
    fn a_lone_answer_names_its_picks_but_never_typed_words() {
        let request = lone(true);
        let named = |given| named(items(&request), &[given]);
        assert_eq!(named(answer(&[1], "")), Some("Postgres".into()));
        assert_eq!(named(answer(&[0, 2], "")), Some("SQLite, Memory".into()));
        assert_eq!(named(answer(&[0], "and Redis")), None);
        assert_eq!(named(answer(&[], "")), None);
        assert_eq!(named(answer(&[7], "")), None, "a pick past the options");
    }

    #[test]
    fn several_questions_are_never_named() {
        let request = ask(&json!([
            {"id": "a", "question": "First?", "options": [{"label": "x"}]},
            {"id": "b", "question": "Second?", "options": [{"label": "y"}]},
        ]));
        let given = [answer(&[0], ""), answer(&[0], "")];
        assert_eq!(named(items(&request), &given), None);
    }

    #[test]
    fn the_field_says_what_its_words_are_for() {
        let request = ask(&json!([
            {"id": "a", "question": "Name?", "options": []},
            {"id": "b", "question": "Which?", "options": [{"label": "x"}]},
            {"id": "c", "question": "Which ones?", "multi": true, "options": [{"label": "x"}]},
        ]));
        let said: Vec<_> = items(&request).iter().map(placeholder).collect();
        assert_eq!(said, [TYPE_ANSWER, OWN_ANSWER, ADD_ANSWER]);
    }

    #[test]
    fn a_second_toggle_takes_a_pick_back() {
        let mut picked = BTreeSet::new();
        toggle(&mut picked, 2);
        toggle(&mut picked, 0);
        assert_eq!(picked, BTreeSet::from([0, 2]));
        toggle(&mut picked, 2);
        assert_eq!(picked, BTreeSet::from([0]));
    }
}
