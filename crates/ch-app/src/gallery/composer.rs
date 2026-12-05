//! The composer page: the board's five composer states, each drawn from the rules the session
//! itself follows, so the placeholder, the action button and the tray's keys are the app's own.

use ch_core::SessionState;
use ch_ui::Palette;
use gpui_kit::{
    AnyElement, Div, FontWeight, InteractiveElement, IntoElement, ParentElement, Stateful, Styled,
    div, px, rgb,
};

use super::{core_figure, figure, side};
use crate::composer_card::{self as card, Hold, Live, Status};
use crate::parts::chip;
use crate::settings::ApprovalMode;
use crate::widgets::{MONO, Run, eyebrow, prompt_chip};

/// As wide as half the gallery window allows; the session's dock is wider.
const SPECIMEN: f32 = 600.0;
const REPO: &str = "c-harness";
const BRANCH: &str = "fix/restore-order";
const MODEL: &str = "Sonnet 5.5";
const DRAFT: &str = "Also add a test for the slow-disk case";
const ATTACHMENT: &str = "restore.rs:41-58";
/// The board's suggestions, written for its sample repository; the app offers general ones.
const SUGGESTIONS: [&str; 3] = [
    "Find why the restore test fails on Windows",
    "Explain what restore.rs does",
    "Add a test for the slow-disk case",
];
/// The board's caret: one pixel wide, a line's height of the field, one pixel after the text.
const CARET_W: f32 = 1.0;
const CARET_H: f32 = 17.0;
const CARET_GAP: f32 = 1.0;
const ATTACHMENT_GAP: f32 = 6.0;
const ATTACHMENT_PAD_X: f32 = 2.0;

/// One of the board's composer states.
struct State {
    caption: &'static str,
    status: Status,
    /// What is typed, if anything.
    draft: Option<&'static str>,
    /// The focused state also shows attaching, which waits for the core.
    focused: bool,
}

const fn live(state: SessionState) -> Status {
    Status::Live(Live {
        hold: Hold::Free,
        state,
        can_prompt: false,
        stopping: false,
    })
}

/// The board's five states in its order.
const STATES: [State; 5] = [
    State {
        caption: "Empty: suggestions offer a first prompt, and Send waits for words",
        status: Status::New { ready: true },
        draft: None,
        focused: false,
    },
    State {
        caption: "Focused with text: a stronger border and a deeper shadow, no ring; attaching a \
                  file waits for the core",
        status: Status::New { ready: true },
        draft: Some(DRAFT),
        focused: true,
    },
    State {
        caption: "During a run: Stop takes Send's place, the model is fixed, and Esc stops the run",
        status: live(SessionState::Running),
        draft: None,
        focused: false,
    },
    State {
        caption: "Request waits: the run holds on the approval, so Stop and Esc stay where the \
                  board shows Send",
        status: live(SessionState::NeedsYou),
        draft: None,
        focused: false,
    },
    State {
        caption: "Landed: the composer dims and takes nothing more",
        status: live(SessionState::Landed),
        draft: None,
        focused: false,
    },
];

pub(super) fn column(id: &'static str, p: Palette) -> Stateful<Div> {
    STATES.iter().enumerate().fold(
        side(id, p).child(eyebrow(p, "Composer")),
        |column, (i, state)| {
            let body = div().id(i).child(specimen(p, state));
            let shown = if state.focused {
                core_figure(p, body, state.caption)
            } else {
                figure(p, body, state.caption)
            };
            column.child(shown)
        },
    )
}

fn specimen(p: Palette, state: &State) -> Div {
    let shown = card::shape(state.status);
    let takes = shown.takes;
    let draft = state.draft.unwrap_or_default();
    let has_draft = !draft.is_empty();
    let field = match state.draft {
        Some(text) => typed(p, text),
        None => div()
            .text_color(rgb(p.text_faint))
            .child(shown.placeholder.clone()),
    };
    let suggestions = (state.status == Status::New { ready: true } && !has_draft).then(|| {
        let chips = SUGGESTIONS
            .iter()
            .enumerate()
            .map(|(i, &text)| prompt_chip(p, ("suggest", i), text, Run::Ready));
        card::suggestions(p, chips).into_any_element()
    });
    let action = if takes.esc_stops() {
        card::stop_button(p)
    } else {
        card::send_button(p, takes.can_send(draft))
    };
    let at = card::place_words(Some(REPO), Some(BRANCH));
    let slots = card::Slots {
        field: field.into_any_element(),
        attachments: state.focused.then(|| attachments(p)),
        suggestions,
        attach: state
            .focused
            .then(|| card::attach_button(p).into_any_element()),
        mode: card::mode_button(p, ApprovalMode::Write, takes.usable()).into_any_element(),
        model: card::model_button(p, MODEL, takes.model_enabled()).into_any_element(),
        action: action.into_any_element(),
        tray: card::tray(p, at.as_deref(), &card::keys(&shown, has_draft)).into_any_element(),
    };
    div()
        .w(px(SPECIMEN))
        .child(card::composer(p, card::look(takes, state.focused), slots))
}

/// Typed words with the caret after them, held still as the board draws it.
pub(super) fn typed(p: Palette, text: &'static str) -> Div {
    let caret = div()
        .ml(px(CARET_GAP))
        .w(px(CARET_W))
        .h(px(CARET_H))
        .bg(rgb(p.text));
    div().flex().items_center().child(text).child(caret)
}

/// The file the board shows attached to the draft.
fn attachments(p: Palette) -> AnyElement {
    let file = chip(p, None, ATTACHMENT)
        .font_family(MONO)
        .font_weight(FontWeight::NORMAL);
    div()
        .flex()
        .flex_wrap()
        .gap(px(ATTACHMENT_GAP))
        .px(px(ATTACHMENT_PAD_X))
        .child(file)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::composer_card::{Keys, Look, Takes};

    fn drawn(state: &State) -> (Takes, Keys, Look) {
        let shown = card::shape(state.status);
        let keys = card::keys(&shown, state.draft.is_some());
        (shown.takes, keys, card::look(shown.takes, state.focused))
    }

    #[test]
    fn the_states_take_what_the_board_shows() {
        let [empty, focused, running, waits, landed] = STATES.each_ref().map(drawn);
        assert_eq!(empty, (Takes::Prompt, Keys::Send, Look::Rest));
        assert_eq!(focused, (Takes::Prompt, Keys::Send, Look::Focused));
        assert_eq!(running, (Takes::Stop, Keys::Stop, Look::Rest));
        assert_eq!(waits, (Takes::Stop, Keys::Stop, Look::Rest));
        assert_eq!(landed, (Takes::Nothing, Keys::Quiet, Look::Dimmed));
    }

    #[test]
    fn only_the_focused_draft_can_be_sent() {
        let sendable: Vec<bool> = STATES
            .iter()
            .map(|state| {
                card::shape(state.status)
                    .takes
                    .can_send(state.draft.unwrap_or_default())
            })
            .collect();
        assert_eq!(sendable, [false, true, false, false, false]);
    }

    #[test]
    fn the_placeholders_are_the_boards_words() {
        let words: Vec<_> = STATES
            .iter()
            .map(|state| card::shape(state.status).placeholder)
            .collect();
        assert_eq!(words[0], card::DESCRIBE);
        assert_eq!(
            words[2],
            "The agent is working. Stop it to send something new"
        );
        assert_eq!(
            words[4],
            "This session has landed. Start a new one to continue"
        );
    }
}
