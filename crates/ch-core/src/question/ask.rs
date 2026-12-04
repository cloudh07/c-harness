//! omp's `ask` dialog: one or more questions, each with its own options, answered together.
//!
//! omp 18.13.1 sends it only to a host that turned it on with `set_ask_dialog`:
//!
//! ```text
//! ask  questions[{ id, question, header?, options[{ label, description? }], multi?, recommended? }]
//!      answered with { answers: [{ id, selectedOptions: [<label>..], customInput? }] }
//! ```
//!
//! One answer per question, in omp's order. A question that is not `multi` takes one option or
//! typed words, never both. The wire allows neither, but omp reads an empty answer to a lone
//! question of that kind as a skip, which stops the run, while an empty `multi` answer is a
//! valid "none". So the card requires an answer to every question that takes one, even among
//! several, where omp would only report it as unanswered. omp never offers
//! an "Other" option: words the person types go back as `customInput`. Any other shape fails the
//! agent's call, so a reply that breaks these rules is an error here and never reaches omp.

use std::collections::BTreeSet;
use std::fmt;

use serde_json::{Value, json};

use super::{AnswerError, Choice};

/// One question of an `ask` dialog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AskItem {
    /// omp's id for the question, which its answer carries back.
    pub id: String,
    /// The question as the agent worded it, so untrusted text.
    pub question: String,
    /// A short label the agent put above the question, if any.
    pub header: Option<String>,
    /// The options in omp's order. None at all is allowed: then only typed words answer it.
    pub options: Vec<Choice>,
    /// Whether more than one option may be picked.
    pub multi: bool,
    /// The option the agent suggests, when it names one the question offers.
    pub recommended: Option<usize>,
}

/// What the person answered to one [`AskItem`].
#[derive(Clone, Default, PartialEq, Eq)]
pub struct AskAnswer {
    /// The positions of the options picked.
    pub picked: BTreeSet<usize>,
    /// Words typed for the question. Sent trimmed, and left out when blank.
    pub typed: String,
}

// Typed words stay out of logs, as they do for every other answer.
impl fmt::Debug for AskAnswer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let typed = if self.typed.trim().is_empty() {
            ""
        } else {
            ".."
        };
        f.debug_struct("AskAnswer")
            .field("picked", &self.picked)
            .field("typed", &typed)
            .finish()
    }
}

impl AskAnswer {
    /// Whether the answer says anything: an option picked or words typed.
    pub fn is_given(&self) -> bool {
        !self.picked.is_empty() || !self.typed.trim().is_empty()
    }
}

/// The questions of an `ask` frame, or `None` when no answer could satisfy omp: no questions,
/// a question without an id or text, an id used twice, or option labels missing or used twice.
pub(super) fn items(frame: &Value) -> Option<Vec<AskItem>> {
    let items = frame
        .get("questions")?
        .as_array()
        .filter(|questions| !questions.is_empty())?
        .iter()
        .map(item)
        .collect::<Option<Vec<_>>>()?;
    distinct(items.iter().map(|item| item.id.as_str())).then_some(items)
}

/// The line the card leads with: the question itself when there is one, else how many.
pub(super) fn title(items: &[AskItem]) -> String {
    match items {
        [only] => only.question.clone(),
        _ => format!("The agent asks {} questions", items.len()),
    }
}

/// The `answers` body for `answers`, one per question in `items`' order.
pub(super) fn reply(items: &[AskItem], answers: &[AskAnswer]) -> Result<Value, AnswerError> {
    if answers.len() != items.len() {
        return Err(AnswerError::WrongKind);
    }
    let answers = items
        .iter()
        .zip(answers)
        .map(|(item, answer)| entry(item, answer))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(json!({ "answers": answers }))
}

fn entry(item: &AskItem, answer: &AskAnswer) -> Result<Value, AnswerError> {
    let labels = answer
        .picked
        .iter()
        .map(|at| item.options.get(*at).map(|option| option.label.as_str()))
        .collect::<Option<Vec<_>>>()
        .ok_or(AnswerError::NotOffered)?;
    let typed = answer.typed.trim();
    match (item.multi, labels.len() + usize::from(!typed.is_empty())) {
        (false, 0) => return Err(AnswerError::Unanswered),
        (false, 2..) => return Err(AnswerError::OneAnswer),
        _ => {}
    }
    let mut entry = json!({ "id": item.id, "selectedOptions": labels });
    if !typed.is_empty() {
        entry["customInput"] = json!(typed);
    }
    Ok(entry)
}

fn item(question: &Value) -> Option<AskItem> {
    let id = question.get("id")?.as_str().filter(|id| !id.is_empty())?;
    let text = question.get("question")?.as_str()?;
    let options = question
        .get("options")?
        .as_array()?
        .iter()
        .map(option)
        .collect::<Option<Vec<_>>>()?;
    if !distinct(options.iter().map(|option| option.label.as_str())) {
        return None;
    }
    let recommended = question
        .get("recommended")
        .and_then(Value::as_u64)
        .and_then(|at| usize::try_from(at).ok())
        .filter(|at| *at < options.len());
    Some(AskItem {
        id: id.to_owned(),
        question: text.to_owned(),
        header: trimmed(question, "header"),
        multi: question.get("multi").and_then(Value::as_bool) == Some(true),
        recommended,
        options,
    })
}

// ponytail: `preview` is dropped; the card has no room to show it beside the option.
fn option(option: &Value) -> Option<Choice> {
    Some(Choice {
        label: option.get("label")?.as_str()?.to_owned(),
        description: trimmed(option, "description"),
    })
}

fn trimmed(value: &Value, key: &str) -> Option<String> {
    value
        .get(key)?
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

fn distinct<'a>(keys: impl IntoIterator<Item = &'a str>) -> bool {
    let mut seen = BTreeSet::new();
    keys.into_iter().all(|key| seen.insert(key))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::question::{QuestionAnswer, QuestionKind, QuestionRequest};

    fn ask(questions: &Value) -> Value {
        json!({
            "type": "extension_ui_request",
            "id": "ui_9",
            "method": "ask",
            "questions": questions,
        })
    }

    fn parse(frame: &Value) -> QuestionRequest {
        QuestionRequest::parse(frame).expect("an ask")
    }

    fn items_of(question: &QuestionRequest) -> &[AskItem] {
        let QuestionKind::Ask(items) = question.kind() else {
            panic!("an ask, got {:?}", question.kind());
        };
        items
    }

    fn answer(picked: &[usize], typed: &str) -> AskAnswer {
        AskAnswer {
            picked: picked.iter().copied().collect(),
            typed: typed.to_owned(),
        }
    }

    fn sent(question: &QuestionRequest, answers: Vec<AskAnswer>) -> Value {
        question
            .reply(&QuestionAnswer::Ask(answers))
            .expect("fits")
            .frame
    }

    /// The request and answer from omp 18.13.1's `docs/rpc.md`, word for word.
    fn documented() -> QuestionRequest {
        parse(&ask(&json!([
            {
                "id": "db",
                "question": "Which database?",
                "options": [{"label": "Postgres"}, {"label": "SQLite"}],
                "recommended": 1,
            },
            {
                "id": "features",
                "question": "Which features?",
                "options": [{"label": "Auth"}, {"label": "Billing"}, {"label": "Search"}],
                "multi": true,
            },
        ])))
    }

    #[test]
    fn the_documented_ask_reads_and_answers_as_omp_documents_it() {
        let question = documented();
        assert_eq!(question.id(), "ui_9");
        assert_eq!(question.title(), "The agent asks 2 questions");
        let read: Vec<_> = items_of(&question)
            .iter()
            .map(|i| (i.id.as_str(), i.multi, i.recommended, i.options.len()))
            .collect();
        assert_eq!(
            read,
            [("db", false, Some(1), 2), ("features", true, None, 3)]
        );
        let reply = question
            .reply(&QuestionAnswer::Ask(vec![
                answer(&[], "  DuckDB\n"),
                answer(&[2, 0], ""),
            ]))
            .expect("fits");
        assert_eq!(
            reply.frame,
            json!({
                "type": "extension_ui_response",
                "id": "ui_9",
                "answers": [
                    {"id": "db", "selectedOptions": [], "customInput": "DuckDB"},
                    {"id": "features", "selectedOptions": ["Auth", "Search"]},
                ],
            })
        );
        assert_eq!(reply.record, reply.frame);
    }

    #[test]
    fn one_question_is_its_own_title_and_keeps_its_header_and_descriptions() {
        let question = parse(&ask(&json!([{
            "id": "q1",
            "question": "Which file holds the cache?",
            "header": "  Cache ",
            "options": [
                {"label": "store.rs", "description": " The SQLite store ", "preview": "fn open()"},
                {"label": "memory.rs", "description": "  "},
            ],
            "recommended": 2,
        }])));
        assert_eq!(question.title(), "Which file holds the cache?");
        let [item] = items_of(&question) else {
            panic!("one question");
        };
        assert_eq!(item.header.as_deref(), Some("Cache"));
        let described: Vec<_> = item
            .options
            .iter()
            .map(|o| o.description.as_deref())
            .collect();
        assert_eq!(described, [Some("The SQLite store"), None]);
        assert_eq!(item.recommended, None, "past the last option");
        assert!(!item.multi);
        for recommended in [json!(-1), json!(0.5), json!("0")] {
            let question = parse(&ask(&json!([{
                "id": "q1", "question": "Which?", "options": [{"label": "a"}],
                "recommended": recommended,
            }])));
            assert_eq!(items_of(&question)[0].recommended, None, "{recommended}");
        }
    }

    #[test]
    fn a_question_with_no_options_is_answered_in_words_and_blank_words_are_no_answer() {
        let question = parse(&ask(&json!([
            {"id": "name", "question": "What should the branch be called?", "options": []},
        ])));
        assert_eq!(
            sent(&question, vec![answer(&[], " fix/cache ")])["answers"],
            json!([{"id": "name", "selectedOptions": [], "customInput": "fix/cache"}])
        );
        assert_eq!(
            question.reply(&QuestionAnswer::Ask(vec![answer(&[], " \n ")])),
            Err(AnswerError::Unanswered),
            "omp would read it as a skip and stop the run"
        );
        let notes = parse(&ask(&json!([
            {"id": "notes", "question": "Anything else?", "options": [], "multi": true},
        ])));
        assert_eq!(
            sent(&notes, vec![answer(&[], " \n ")])["answers"],
            json!([{"id": "notes", "selectedOptions": []}]),
            "omp reads an empty multi answer as none, not as a skip"
        );
    }

    #[test]
    fn a_question_that_is_not_multi_takes_one_answer_and_blank_words_do_not_count() {
        let question = documented();
        let with = |db: AskAnswer| question.reply(&QuestionAnswer::Ask(vec![db, answer(&[], "")]));
        assert_eq!(with(answer(&[0, 1], "")), Err(AnswerError::OneAnswer));
        assert_eq!(with(answer(&[0], "MySQL")), Err(AnswerError::OneAnswer));
        let picked = with(answer(&[1], "   ")).expect("fits").frame;
        assert_eq!(
            picked["answers"][0],
            json!({"id": "db", "selectedOptions": ["SQLite"]})
        );
        assert_eq!(with(answer(&[], "  ")), Err(AnswerError::Unanswered));
        let multi = sent(&question, vec![answer(&[0], ""), answer(&[0, 1], "Export")]);
        assert_eq!(
            multi["answers"][1],
            json!({"id": "features", "selectedOptions": ["Auth", "Billing"], "customInput": "Export"})
        );
    }

    #[test]
    fn answers_that_do_not_fit_are_errors_and_skip_cancels() {
        let question = documented();
        let reply = |answers: Vec<AskAnswer>| question.reply(&QuestionAnswer::Ask(answers));
        assert_eq!(reply(vec![answer(&[0], "")]), Err(AnswerError::WrongKind));
        assert_eq!(
            reply(vec![answer(&[0], ""), answer(&[], ""), answer(&[], "")]),
            Err(AnswerError::WrongKind)
        );
        assert_eq!(
            reply(vec![answer(&[2], ""), answer(&[], "")]),
            Err(AnswerError::NotOffered)
        );
        assert_eq!(
            question.reply(&QuestionAnswer::Pick(0)),
            Err(AnswerError::WrongKind)
        );
        assert_eq!(
            question.reply(&QuestionAnswer::Skip).expect("fits").frame,
            json!({"type": "extension_ui_response", "id": "ui_9", "cancelled": true})
        );
        let select = parse(&json!({
            "type": "extension_ui_request", "id": "ui_3", "method": "select",
            "title": "Which?", "options": ["a"],
        }));
        assert_eq!(
            select.reply(&QuestionAnswer::Ask(vec![answer(&[0], "")])),
            Err(AnswerError::WrongKind)
        );
    }

    #[test]
    fn typed_words_stay_out_of_debug_output() {
        let answers = QuestionAnswer::Ask(vec![answer(&[1], "hunter2"), answer(&[], " ")]);
        let shown = format!("{answers:?}");
        assert!(!shown.contains("hunter2"), "{shown}");
        assert!(shown.contains("picked: {1}"), "{shown}");
        assert!(answer(&[], " x ").is_given());
        assert!(answer(&[0], "").is_given());
        assert!(!answer(&[], " \t").is_given());
    }

    #[test]
    fn asks_no_answer_could_satisfy_are_not_questions() {
        let good = |extra: Value| {
            let mut q = json!({"id": "q1", "question": "Which?", "options": [{"label": "a"}]});
            if let (Some(q), Value::Object(extra)) = (q.as_object_mut(), extra) {
                q.extend(extra);
            }
            q
        };
        let without_id = json!({
            "type": "extension_ui_request",
            "method": "ask",
            "questions": [good(json!({}))],
        });
        let frames = [
            without_id,
            json!({"type": "extension_ui_request", "id": "ui_9", "method": "ask"}),
            ask(&json!({})),
            ask(&json!([])),
            ask(&json!(["q1"])),
            ask(&json!([good(json!({"id": ""}))])),
            ask(&json!([good(json!({"id": 1}))])),
            ask(&json!([good(json!({})), good(json!({}))])),
            ask(&json!([good(json!({"question": null}))])),
            ask(&json!([good(json!({"options": null}))])),
            ask(&json!([good(json!({"options": ["a"]}))])),
            ask(&json!([good(json!({"options": [{"label": 1}]}))])),
            ask(&json!([good(
                json!({"options": [{"label": "a"}, {"label": "a"}]})
            )])),
        ];
        for frame in frames {
            assert_eq!(QuestionRequest::parse(&frame), None, "{frame}");
        }
        assert!(QuestionRequest::parse(&ask(&json!([good(json!({}))]))).is_some());
    }
}
