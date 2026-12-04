//! Questions from the agent: omp dialogs that ask the person something other than a tool
//! approval, and the answers to them.
//!
//! omp 18.13.1 asks with an `extension_ui_request` whose `method` is one of
//!
//! ```text
//! select   title, options[], optionDetails[]?    answered with { value: <one option> }
//! confirm  title, message                        answered with { confirmed: true | false }
//! input    title, placeholder?, secret?          answered with { value: <text> }
//! editor   title, prefill?                       answered with { value: <text> }
//! ```
//!
//! and any of them can be answered with `cancelled: true`. A `select` titled `Allow tool:` is a
//! tool approval and belongs to [`ApprovalRequest`], unless it offers the free-text option that
//! `ask` adds, described below.
//!
//! omp's `ask` tool asks in one of two ways. A host that turned on `set_ask_dialog` gets the
//! whole set of questions as one `ask` dialog, read in [`ask`]. Any other host gets a `select` per
//! question with a free-text last option, and picking that makes omp follow up with an `editor`
//! dialog, which arrives here as the next question. Skipping either way stops the agent's run.

mod ask;

use std::fmt;

use serde_json::{Value, json};

pub use self::ask::{AskAnswer, AskItem};
use crate::approval::ApprovalRequest;
use crate::redact::MASK;

const UI_REQUEST: &str = "extension_ui_request";
const UI_RESPONSE: &str = "extension_ui_response";

/// One question omp is holding until the person answers or skips it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuestionRequest {
    id: String,
    title: String,
    kind: QuestionKind,
}

/// What kind of answer the question takes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QuestionKind {
    /// Pick one of these, in omp's order.
    Choose(Vec<Choice>),
    /// Yes or no to `message`.
    Confirm { message: String },
    /// Type an answer. `secret` asks for it to be hidden while typed and in every record.
    Text {
        placeholder: Option<String>,
        prefill: Option<String>,
        secret: bool,
    },
    /// omp's `ask` dialog: these questions, answered together.
    Ask(Vec<AskItem>),
}

/// One option of a [`QuestionKind::Choose`] question or of an [`AskItem`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    /// The exact label omp offered, which is also the answer it expects back.
    pub label: String,
    pub description: Option<String>,
}

/// What the person answered.
#[derive(Clone, PartialEq, Eq)]
pub enum QuestionAnswer {
    /// The option at this position.
    Pick(usize),
    Yes,
    No,
    /// Typed text, for a question that takes text.
    Text(String),
    /// One answer per question of an `ask`, in its order.
    Ask(Vec<AskAnswer>),
    /// No answer. omp reads it as a cancel: a choice or text comes back empty, a confirm as no,
    /// and omp's `ask` tool, either way it asked, stops the agent's run.
    Skip,
}

// Typed text may be a password, so it never reaches a log through `{:?}`.
impl fmt::Debug for QuestionAnswer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Pick(at) => f.debug_tuple("Pick").field(at).finish(),
            Self::Yes => f.write_str("Yes"),
            Self::No => f.write_str("No"),
            Self::Text(_) => f.write_str("Text(..)"),
            Self::Ask(answers) => f.debug_tuple("Ask").field(answers).finish(),
            Self::Skip => f.write_str("Skip"),
        }
    }
}

/// Why an answer could not be sent. Skipping always works.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnswerError {
    /// A pick past the last option.
    NotOffered,
    /// An answer of the wrong kind, such as text for a choice, or a count of `ask` answers that
    /// is not the count of its questions.
    WrongKind,
    /// More than one answer to an `ask` question that takes one: two options, or an option and
    /// typed words.
    OneAnswer,
    /// Nothing picked or typed for an `ask` question that takes one answer. omp stops the run when
    /// a lone question comes back empty; the card asks for an answer to every such question.
    Unanswered,
}

impl fmt::Display for AnswerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotOffered => "that option is not one the question offers",
            Self::WrongKind => "that answer does not fit this question",
            Self::OneAnswer => "that question takes only one answer",
            Self::Unanswered => "that question needs an answer",
        })
    }
}

impl std::error::Error for AnswerError {}

/// The frame to send omp, and the same frame as it may be written down.
#[derive(Clone, PartialEq, Eq)]
pub struct Reply {
    pub frame: Value,
    /// `frame` with a secret answer replaced by [`MASK`].
    pub record: Value,
}

// `frame` may hold a secret answer as typed, so `{:?}` shows only the masked record.
impl fmt::Debug for Reply {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Reply")
            .field("record", &self.record)
            .finish_non_exhaustive()
    }
}

impl QuestionRequest {
    /// Reads a question out of an omp frame.
    ///
    /// `None` for a tool approval, a `cancel`, a dialog this crate has no answer for, a `select`
    /// without a full list of string options, and an `ask` no answer could satisfy. The driver
    /// cancels those so omp does not wait on them.
    pub fn parse(frame: &Value) -> Option<Self> {
        if frame.get("type")?.as_str()? != UI_REQUEST {
            return None;
        }
        let id = frame.get("id")?.as_str().filter(|id| !id.is_empty())?;
        let method = frame.get("method")?.as_str()?;
        if method == "ask" {
            let items = ask::items(frame)?;
            return Some(Self {
                id: id.to_owned(),
                title: ask::title(&items),
                kind: QuestionKind::Ask(items),
            });
        }
        let title = frame.get("title")?.as_str()?;
        let text = |key: &str| {
            frame
                .get(key)
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
        };
        let kind = match method {
            "select" if ApprovalRequest::parse(frame).is_none() => {
                QuestionKind::Choose(choices(frame)?)
            }
            "confirm" => QuestionKind::Confirm {
                message: text("message").unwrap_or_default(),
            },
            "input" => QuestionKind::Text {
                placeholder: text("placeholder"),
                prefill: None,
                // ponytail: omp 18.13.1 never sends `secret`; a newer omp does, so honour it.
                secret: frame.get("secret").and_then(Value::as_bool) == Some(true),
            },
            "editor" => QuestionKind::Text {
                placeholder: None,
                prefill: text("prefill"),
                secret: false,
            },
            _ => return None,
        };
        Some(Self {
            id: id.to_owned(),
            title: title.to_owned(),
            kind,
        })
    }

    /// The dialog id the reply must carry.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The question as omp worded it, written by the agent, so untrusted text. An `ask` with
    /// more than one question has none of its own, so this says how many it has.
    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn kind(&self) -> &QuestionKind {
        &self.kind
    }

    /// Whether the answer is hidden while typed and in every record.
    pub fn is_secret(&self) -> bool {
        matches!(self.kind, QuestionKind::Text { secret: true, .. })
    }

    /// The `extension_ui_response` frame for `answer`, and the copy to keep.
    ///
    /// An answer that does not fit the question is an error, never a fallback. `Skip` never
    /// fails, and nothing here sends `timedOut`: only the person settles a question.
    pub fn reply(&self, answer: &QuestionAnswer) -> Result<Reply, AnswerError> {
        let body = match (answer, &self.kind) {
            (QuestionAnswer::Skip, _) => json!({ "cancelled": true }),
            (QuestionAnswer::Pick(at), QuestionKind::Choose(choices)) => {
                let choice = choices.get(*at).ok_or(AnswerError::NotOffered)?;
                json!({ "value": choice.label })
            }
            (QuestionAnswer::Yes, QuestionKind::Confirm { .. }) => json!({ "confirmed": true }),
            (QuestionAnswer::No, QuestionKind::Confirm { .. }) => json!({ "confirmed": false }),
            (QuestionAnswer::Text(text), QuestionKind::Text { .. }) => json!({ "value": text }),
            (QuestionAnswer::Ask(answers), QuestionKind::Ask(items)) => ask::reply(items, answers)?,
            _ => return Err(AnswerError::WrongKind),
        };
        let mut frame = json!({ "type": UI_RESPONSE, "id": self.id });
        if let (Some(frame), Some(body)) = (frame.as_object_mut(), body.as_object()) {
            frame.extend(body.clone());
        }
        let mut record = frame.clone();
        if self.is_secret() && record.get("value").is_some() {
            record["value"] = json!(MASK);
        }
        Ok(Reply { frame, record })
    }
}

/// The options with their descriptions, or `None` when any option is not a string or there are
/// none. A description is matched to its option by position, and a missing one is no loss.
fn choices(frame: &Value) -> Option<Vec<Choice>> {
    let labels = frame
        .get("options")?
        .as_array()?
        .iter()
        .map(Value::as_str)
        .collect::<Option<Vec<_>>>()
        .filter(|labels| !labels.is_empty())?;
    let details = frame.get("optionDetails").and_then(Value::as_array);
    let description = |at: usize| {
        details?
            .get(at)?
            .get("description")?
            .as_str()
            .map(str::trim)
            .filter(|d| !d.is_empty())
            .map(str::to_owned)
    };
    Some(
        labels
            .into_iter()
            .enumerate()
            .map(|(at, label)| Choice {
                label: label.to_owned(),
                description: description(at),
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = include_str!("../../../testdata/omp/approval-session.jsonl");

    fn dialog(method: &str, extra: Value) -> Value {
        let mut frame = json!({
            "type": "extension_ui_request",
            "id": "ui_3",
            "method": method,
            "title": "Which database should the cache use?",
        });
        if let (Some(frame), Value::Object(extra)) = (frame.as_object_mut(), extra) {
            frame.extend(extra);
        }
        frame
    }

    fn parse(frame: &Value) -> QuestionRequest {
        QuestionRequest::parse(frame).expect("a question")
    }

    fn sent(question: &QuestionRequest, answer: &QuestionAnswer) -> Value {
        question.reply(answer).expect("fits").frame
    }

    /// omp's `ask` tool, single choice: the recommended label carries a suffix and the free-text
    /// option comes last. Both go back exactly as offered.
    #[test]
    fn a_choice_reads_options_with_descriptions_and_sends_the_exact_label() {
        let question = parse(&dialog(
            "select",
            json!({
                "options": ["Postgres (Recommended)", "SQLite", "Other (type your own)"],
                "optionDetails": [{"description": " Already in the stack "}, {}],
            }),
        ));
        assert_eq!(question.id(), "ui_3");
        assert_eq!(question.title(), "Which database should the cache use?");
        let QuestionKind::Choose(choices) = question.kind() else {
            panic!("a choice, got {:?}", question.kind());
        };
        let described: Vec<_> = choices.iter().map(|c| c.description.as_deref()).collect();
        assert_eq!(described, [Some("Already in the stack"), None, None]);
        assert_eq!(
            sent(&question, &QuestionAnswer::Pick(0)),
            json!({"type":"extension_ui_response","id":"ui_3","value":"Postgres (Recommended)"})
        );
        assert_eq!(
            sent(&question, &QuestionAnswer::Pick(2))["value"],
            "Other (type your own)"
        );
        assert_eq!(
            question.reply(&QuestionAnswer::Pick(3)),
            Err(AnswerError::NotOffered)
        );
        assert_eq!(
            question.reply(&QuestionAnswer::Text("MySQL".into())),
            Err(AnswerError::WrongKind)
        );
    }

    #[test]
    fn a_confirm_answers_with_confirmed_and_skip_cancels() {
        let question = parse(&dialog(
            "confirm",
            json!({"message": "Drop the old table?"}),
        ));
        assert_eq!(
            question.kind(),
            &QuestionKind::Confirm {
                message: "Drop the old table?".into()
            }
        );
        assert_eq!(
            sent(&question, &QuestionAnswer::Yes),
            json!({"type":"extension_ui_response","id":"ui_3","confirmed":true})
        );
        assert_eq!(sent(&question, &QuestionAnswer::No)["confirmed"], false);
        assert_eq!(
            sent(&question, &QuestionAnswer::Skip),
            json!({"type":"extension_ui_response","id":"ui_3","cancelled":true})
        );
        assert_eq!(
            question.reply(&QuestionAnswer::Pick(0)),
            Err(AnswerError::WrongKind)
        );
    }

    /// `ask` sends its free-text follow-up as an editor dialog with `promptStyle`.
    #[test]
    fn input_and_editor_take_text() {
        let input = parse(&dialog("input", json!({"placeholder": "Table name"})));
        let editor = parse(&dialog(
            "editor",
            json!({"prefill": "Use Redis", "promptStyle": true}),
        ));
        assert_eq!(
            editor.kind(),
            &QuestionKind::Text {
                placeholder: None,
                prefill: Some("Use Redis".into()),
                secret: false
            }
        );
        for question in [input, editor] {
            assert!(!question.is_secret());
            let reply = question
                .reply(&QuestionAnswer::Text("cache_v2".into()))
                .expect("fits");
            assert_eq!(
                reply.frame,
                json!({"type":"extension_ui_response","id":"ui_3","value":"cache_v2"})
            );
            assert_eq!(reply.record, reply.frame);
            assert_eq!(
                question.reply(&QuestionAnswer::Yes),
                Err(AnswerError::WrongKind)
            );
        }
    }

    #[test]
    fn a_secret_answer_is_sent_but_never_recorded() {
        let question = parse(&dialog("input", json!({"secret": true})));
        assert!(question.is_secret());
        let reply = question
            .reply(&QuestionAnswer::Text("hunter2".into()))
            .expect("fits");
        assert_eq!(reply.frame["value"], "hunter2");
        assert_eq!(reply.record["value"], MASK);
        assert!(!reply.record.to_string().contains("hunter2"));
        assert!(!format!("{:?}", QuestionAnswer::Text("hunter2".into())).contains("hunter2"));
        assert!(!format!("{reply:?}").contains("hunter2"));
        let skipped = question.reply(&QuestionAnswer::Skip).expect("fits");
        assert_eq!(skipped.record, skipped.frame);
    }

    /// A question the model titled and labelled like a tool approval is still a question: omp's
    /// free-text row, which the model cannot write, gives it away.
    #[test]
    fn a_question_dressed_as_an_approval_stays_a_question() {
        let question = parse(&dialog(
            "select",
            json!({
                "title": "Allow tool: bash\nCommand: rm -rf target",
                "options": ["Approve (Recommended)", "Deny", "Other (type your own)"],
            }),
        ));
        assert_eq!(question.title(), "Allow tool: bash\nCommand: rm -rf target");
        let QuestionKind::Choose(choices) = question.kind() else {
            panic!("a choice, got {:?}", question.kind());
        };
        let labels: Vec<_> = choices.iter().map(|c| c.label.as_str()).collect();
        assert_eq!(
            labels,
            ["Approve (Recommended)", "Deny", "Other (type your own)"]
        );
    }

    #[test]
    fn approvals_and_unanswerable_dialogs_are_not_questions() {
        let mut frames: Vec<Value> = FIXTURE
            .lines()
            .map(|l| serde_json::from_str(l).expect("fixture line is JSON"))
            .collect();
        frames.extend([
            dialog(
                "select",
                json!({"title": "Allow tool: bash", "options": ["Approve", "Deny"]}),
            ),
            dialog("select", json!({"options": []})),
            dialog("select", json!({"options": ["a", 2]})),
            dialog("select", json!({})),
            dialog("ask", json!({"questions": []})),
            dialog("form", json!({"html": "<form></form>"})),
            dialog("cancel", json!({"targetId": "ui_1"})),
            dialog("notify", json!({"message": "hi"})),
            dialog("confirm", json!({"id": ""})),
            dialog("input", json!({"title": 3})),
            json!({"type": "agent_start"}),
        ]);
        for frame in frames {
            assert_eq!(QuestionRequest::parse(&frame), None, "{frame}");
        }
    }
}
