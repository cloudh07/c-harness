//! Answering the questions the agent asks mid-run: what the person picked or typed goes to omp,
//! and a line that never repeats typed text takes the card's place.

use ch_core::{QuestionAnswer, QuestionRequest};
use gpui_kit::base::input::InputEvent;
use gpui_kit::{Context, Window};

use super::answers::{How, Spot};
use super::message::Message;
use super::{Phase, SessionView};
use crate::question_card::{Act, key_pick, settled_line};

/// The questions still waiting on the person, while the runner is there to take an answer.
fn open(phase: &Phase) -> &[QuestionRequest] {
    match phase {
        Phase::Live(live) if !live.driver.closed() => live.driver.session().pending_questions(),
        Phase::Live(_)
        | Phase::Empty
        | Phase::Launching { .. }
        | Phase::Resuming { .. }
        | Phase::LaunchFailed { .. } => &[],
    }
}

impl SessionView {
    /// Keeps a draft for each open question and drops the rest, with anything typed into them,
    /// before the frame draws the cards.
    pub(super) fn sync_questions(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.drafts.sync(open(&self.phase), window, cx);
    }

    /// Sends `answer` to question `id` and leaves its line where the reply had got to.
    pub(crate) fn answer_question(
        &mut self,
        id: &str,
        answer: &QuestionAnswer,
        cx: &mut Context<Self>,
    ) {
        if let Phase::Live(live) = &mut self.phase {
            let at = chrono::Local::now().format("%H:%M").to_string();
            // Worked out first: once omp has the answer, the question is no longer open.
            let line = live
                .driver
                .session()
                .pending_questions()
                .iter()
                .find(|request| request.id() == id)
                .map(|request| settled_line(request, answer, &at));
            let spot = Spot::after(live.driver.reply(), live.driver.run_tool_calls());
            match live.driver.answer_question(id, answer) {
                Ok(()) => {
                    if let Some((glyph, words)) = line {
                        live.answers.add(How::Asked { glyph, words }, spot);
                    }
                }
                Err(message) => self.message = Some(Message::Failed(message)),
            }
        }
        cx.notify();
    }

    /// Does what button `act` on question `id`'s card says.
    pub(crate) fn question_act(&mut self, id: &str, act: Act, cx: &mut Context<Self>) {
        let answer = match act {
            Act::Send => open(&self.phase)
                .iter()
                .find(|request| request.id() == id)
                .and_then(|request| self.drafts.answer_of(request, cx)),
            Act::Yes => Some(QuestionAnswer::Yes),
            Act::No => Some(QuestionAnswer::No),
            Act::Skip => Some(QuestionAnswer::Skip),
        };
        if let Some(answer) = answer {
            self.answer_question(id, &answer, cx);
        }
    }

    /// Picks option `at` of question `question` on dialog `id` (0 on any card but an `ask`) and
    /// brings focus to its card, so the keys answer it.
    pub(crate) fn pick_option(
        &mut self,
        id: &str,
        picked: (usize, usize),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(focus) = self.drafts.pick(id, picked, window, cx) {
            window.focus(&focus, cx);
        }
        cx.notify();
    }

    /// Handles `key` pressed on question `id`'s card: a number picks that option and Enter sends
    /// the option picked. Whether the card used the key.
    pub(crate) fn question_key(
        &mut self,
        id: &str,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if key == "enter" {
            // Kept even with nothing picked, so Enter on the card never reaches anything else.
            self.question_act(id, Act::Send, cx);
            return true;
        }
        let picked = open(&self.phase)
            .iter()
            .find(|request| request.id() == id)
            .and_then(|request| key_pick(key, request));
        let Some(at) = picked else {
            return false;
        };
        self.pick_option(id, (0, at), window, cx);
        true
    }

    /// Follows the text field of question `question` on dialog `id`: Enter sends, and the card
    /// redraws as the text and the focus change.
    pub(crate) fn on_question_field(
        &mut self,
        id: &str,
        question: usize,
        event: &InputEvent,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::PressEnter { shift: false, .. } => self.question_act(id, Act::Send, cx),
            InputEvent::PressEnter { .. } => {}
            InputEvent::Change => {
                self.drafts.note_typed(id, question, cx);
                cx.notify();
            }
            InputEvent::Focus => {
                self.drafts.note_focus(id, question, true);
                cx.notify();
            }
            InputEvent::Blur => {
                self.drafts.note_focus(id, question, false);
                cx.notify();
            }
        }
    }
}
