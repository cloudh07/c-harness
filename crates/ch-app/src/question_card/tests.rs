//! The question card's own rules: the line an answer leaves, the keys, and the buttons.

use std::collections::BTreeSet;

use ch_core::AskAnswer;
use serde_json::{Value, json};

use super::*;

fn ask(params: &Value) -> QuestionRequest {
    QuestionRequest::parse(params).expect("a question")
}

fn choose() -> QuestionRequest {
    ask(&json!({
        "type": "extension_ui_request",
        "method": "select",
        "id": "q-1",
        "title": "Which database should the cache use?",
        "options": ["SQLite", "Postgres", "Something else"],
    }))
}

fn text(secret: bool) -> QuestionRequest {
    let method = if secret { "input" } else { "editor" };
    ask(&json!({
        "type": "extension_ui_request",
        "method": method,
        "id": "q-2",
        "title": "What should the branch be called?",
        "secret": secret,
    }))
}

fn asking(questions: &Value) -> QuestionRequest {
    ask(&json!({
        "type": "extension_ui_request",
        "method": "ask",
        "id": "q-4",
        "questions": questions,
    }))
}

fn lone_ask() -> QuestionRequest {
    asking(&json!([{"id": "db", "question": "Which database?",
        "options": [{"label": "SQLite"}, {"label": "Postgres"}]}]))
}

fn pair_ask() -> QuestionRequest {
    asking(&json!([
        {"id": "db", "question": "Which database?", "options": [{"label": "SQLite"}]},
        {"id": "checks", "question": "Which checks?", "multi": true,
            "options": [{"label": "Lint"}]},
    ]))
}

#[test]
fn a_picked_option_is_named_in_its_line() {
    let line = settled_line(&choose(), &QuestionAnswer::Pick(1), "14:02");
    assert_eq!(
        line,
        (Icon::Check, "Answered by you, 14:02: Postgres".into())
    );
}

#[test]
fn typed_text_never_reaches_the_line() {
    let answer = QuestionAnswer::Text("hunter2".into());
    let (_, words) = settled_line(&text(false), &answer, "09:15");
    assert_eq!(words, "Answered by you, 09:15");
    assert!(!words.contains("hunter2"));
}

#[test]
fn yes_no_and_skip_each_say_what_the_person_did() {
    let request = choose();
    let line = |answer| settled_line(&request, &answer, "10:00");
    assert_eq!(line(QuestionAnswer::Yes).1, "Answered yes by you, 10:00");
    assert_eq!(line(QuestionAnswer::No).1, "Answered no by you, 10:00");
    assert_eq!(
        line(QuestionAnswer::Skip),
        (Icon::X, "Skipped by you, 10:00".into())
    );
}

#[test]
fn a_pick_past_the_options_still_leaves_a_line() {
    let line = settled_line(&choose(), &QuestionAnswer::Pick(7), "10:00");
    assert_eq!(line.1, "Answered by you, 10:00");
}

#[test]
fn number_keys_pick_only_the_options_there_are() {
    let request = choose();
    assert_eq!(key_pick("1", &request), Some(0));
    assert_eq!(key_pick("3", &request), Some(2));
    assert_eq!(key_pick("4", &request), None, "only three options");
    assert_eq!(key_pick("0", &request), None);
    assert_eq!(key_pick("a", &request), None);
    assert_eq!(key_pick("1", &text(false)), None, "not a list");
}

#[test]
fn every_kind_has_one_primary_answer_and_a_way_to_skip() {
    let confirm = ask(&json!({
        "type": "extension_ui_request",
        "method": "confirm",
        "id": "q-3",
        "title": "Keep the old config?",
        "message": "",
    }));
    for request in [
        choose(),
        text(false),
        text(true),
        confirm,
        lone_ask(),
        pair_ask(),
    ] {
        let list = answers(request.kind(), true);
        let primaries = list.iter().filter(|(_, tone, ..)| *tone == Tone::Primary);
        assert_eq!(primaries.count(), 1, "{}", request.title());
        assert!(list.iter().any(|(act, ..)| *act == Act::Skip));
    }
}

#[test]
fn send_waits_for_an_answer_but_skip_never_does() {
    let list = answers(choose().kind(), false);
    assert_eq!(
        list.iter()
            .map(|(act, _, _, enabled)| (*act, *enabled))
            .collect::<Vec<_>>(),
        [(Act::Send, false), (Act::Skip, true)]
    );
}

#[test]
fn only_spaces_is_no_answer_but_text_goes_as_typed() {
    assert_eq!(typed_answer("   "), None);
    assert_eq!(
        typed_answer(" main "),
        Some(QuestionAnswer::Text(" main ".into()))
    );
}

#[test]
fn an_ask_counts_its_answers_on_send_and_says_skip_stops_the_run() {
    let labels = |request: &QuestionRequest| {
        answers(request.kind(), true)
            .into_iter()
            .map(|(_, _, label, _)| label)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        labels(&lone_ask()),
        ["Send answer", "Skip and stop the run"]
    );
    assert_eq!(
        labels(&pair_ask()),
        ["Send answers", "Skip and stop the run"]
    );
}

#[test]
fn number_keys_pick_on_an_ask_only_when_it_asks_one_question() {
    assert_eq!(key_pick("2", &lone_ask()), Some(1));
    assert_eq!(key_pick("3", &lone_ask()), None, "only two options");
    assert_eq!(
        key_pick("1", &pair_ask()),
        None,
        "no one question to pick on"
    );
}

#[test]
fn an_answered_ask_names_a_lone_pick_and_never_typed_words() {
    let pick = |at: usize| AskAnswer {
        picked: BTreeSet::from([at]),
        typed: String::new(),
    };
    let line = |request: &QuestionRequest, given: Vec<AskAnswer>| {
        settled_line(request, &QuestionAnswer::Ask(given), "11:30")
    };
    assert_eq!(
        line(&lone_ask(), vec![pick(1)]),
        (Icon::Check, "Answered by you, 11:30: Postgres".into())
    );
    let typed = AskAnswer {
        picked: BTreeSet::new(),
        typed: "hunter2".into(),
    };
    assert_eq!(line(&lone_ask(), vec![typed]).1, "Answered by you, 11:30");
    assert_eq!(
        line(&pair_ask(), vec![pick(0), pick(0)]).1,
        "Answered by you, 11:30"
    );
}
