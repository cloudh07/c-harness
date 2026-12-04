//! A question the agent asks the person mid-run, drawn as the board's question card, and the
//! line that takes its place once it is answered or skipped.
//!
//! omp asks through the same dialogs as an approval, but it wants an answer, not a go-ahead: a
//! pick from a list, a yes or no, or a line of text. The card reads top down: the Question chip
//! and the question, then the options, the message or the field, then the answers. It never
//! takes focus when it appears, so a key meant for the prompt never answers it. A click on an
//! option, or on the field, brings focus to the card; Tab reaches it as well. omp's `ask`, one or
//! more questions answered together, is drawn by [`ask`].

mod ask;

pub use self::ask::{Asked, placeholder as ask_placeholder};

use ch_core::{Choice, QuestionAnswer, QuestionKind, QuestionRequest, SessionState};
use ch_ui::tokens::TextStyle;
use ch_ui::{Palette, tokens};
use gpui_kit::base::input::{InputEvent, InputState, TextareaState};
use gpui_kit::base::{Button, Input, Textarea};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, App, AppContext, BoxShadow, ClickEvent, Context, Div, Entity, FocusHandle,
    InteractiveElement, IntoElement, KeyDownEvent, ParentElement, SharedString, Stateful,
    StatefulInteractiveElement, Styled, Subscription, Window, div, px, rgb,
};

use crate::approval_card::{frame, top, why_line};
use crate::assets::{Icon, icon};
use crate::parts::{chip, kbd, status_lead};
use crate::session_view::SessionView;
use crate::thread_rows::typed;
use crate::widgets::{MONO, Tone, button, drop_shadows, focus_ring_at, on_ground};

/// The board's card is narrower than an approval: a question is read, not inspected.
const MAX_W: f32 = 440.0;
/// The option list's corners, between a control's and the card's.
const OPTIONS_RADIUS: f32 = 10.0;
/// One option: the gap between radio, words and key, and its padding.
const ROW_GAP: f32 = 10.0;
const ROW_PAD_X: f32 = 12.0;
const ROW_PAD_Y: f32 = 9.0;
/// The radio's column, its circle, and the ring at rest and once picked.
const RADIO_BOX: f32 = 16.0;
const RADIO: f32 = 14.0;
const RADIO_RING: f32 = 1.5;
const RADIO_RING_PICKED: f32 = 4.5;
/// A checkbox's corners, and the tick drawn in it once picked.
const CHECK_RADIUS: f32 = 4.0;
const CHECK_TICK: f32 = 10.0;
/// The type an option's description is set in.
const DESCRIPTION: TextStyle = TextStyle {
    size: 12.0,
    line: 18.0,
};
/// The field: its least height and padding.
const FIELD_H: f32 = 34.0;
const FIELD_PAD_X: f32 = 10.0;
const FIELD_PAD_Y: f32 = 6.0;
/// The most rows the text field grows to before it scrolls.
const FIELD_ROWS: usize = 6;
/// Between the answers, and above them.
const ACTIONS_GAP: f32 = 8.0;
const ACTIONS_TOP: f32 = 2.0;
/// Options past this many get no number key.
const KEYED: usize = 9;

const CHIP: &str = "Question";
const TYPE_ANSWER: &str = "Type your answer";
const SECRET_HINT: &str = "Hidden as you type and in the session record.";

/// What a button on the card does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// Sends the option picked or the text typed.
    Send,
    Yes,
    No,
    Skip,
}

impl Act {
    fn key(self) -> &'static str {
        match self {
            Self::Send => "send",
            Self::Yes => "yes",
            Self::No => "no",
            Self::Skip => "skip",
        }
    }
}

/// The card's buttons for `kind`: what each does, its tone, its words and whether it can be
/// pressed. Exactly one is primary.
fn answers(kind: &QuestionKind, can_send: bool) -> Vec<(Act, Tone, &'static str, bool)> {
    match kind {
        QuestionKind::Confirm { .. } => vec![
            (Act::Yes, Tone::Primary, "Answer yes", true),
            (Act::No, Tone::Plain, "Answer no", true),
            (Act::Skip, Tone::Plain, "Skip question", true),
        ],
        QuestionKind::Choose(_) | QuestionKind::Text { .. } => vec![
            (Act::Send, Tone::Primary, "Send answer", can_send),
            (Act::Skip, Tone::Plain, "Skip question", true),
        ],
        // omp stops the agent's run when an `ask` is skipped, so the button says so.
        QuestionKind::Ask(items) => {
            let send = if items.len() == 1 {
                "Send answer"
            } else {
                "Send answers"
            };
            vec![
                (Act::Send, Tone::Primary, send, can_send),
                (Act::Skip, Tone::Plain, "Skip and stop the run", true),
            ]
        }
    }
}

/// The option number key `key` picks on `request`, when it is one of its first nine. An `ask`
/// takes number keys only when it asks one question.
pub fn key_pick(key: &str, request: &QuestionRequest) -> Option<usize> {
    let options = match request.kind() {
        QuestionKind::Choose(choices) => choices.len(),
        QuestionKind::Ask(items) => match items.as_slice() {
            [only] => only.options.len(),
            _ => return None,
        },
        QuestionKind::Confirm { .. } | QuestionKind::Text { .. } => return None,
    };
    let number: usize = key.parse().ok()?;
    (1..=options.min(KEYED))
        .contains(&number)
        .then(|| number - 1)
}

/// The glyph and words of the line an answered question leaves, `at` being the local time of
/// day. Typed text is never repeated, so a secret never reaches the thread.
pub fn settled_line(
    request: &QuestionRequest,
    answer: &QuestionAnswer,
    at: &str,
) -> (Icon, String) {
    match answer {
        QuestionAnswer::Pick(index) => {
            let label = match request.kind() {
                QuestionKind::Choose(choices) => choices.get(*index).map(|c| c.label.as_str()),
                QuestionKind::Confirm { .. } | QuestionKind::Text { .. } | QuestionKind::Ask(_) => {
                    None
                }
            };
            (Icon::Check, answered(at, label))
        }
        QuestionAnswer::Ask(given) => {
            let named = match request.kind() {
                QuestionKind::Ask(items) => ask::named(items, given),
                QuestionKind::Choose(_)
                | QuestionKind::Confirm { .. }
                | QuestionKind::Text { .. } => None,
            };
            (Icon::Check, answered(at, named.as_deref()))
        }
        QuestionAnswer::Yes => (Icon::Check, format!("Answered yes by you, {at}")),
        QuestionAnswer::No => (Icon::Check, format!("Answered no by you, {at}")),
        QuestionAnswer::Text(_) => (Icon::Check, answered(at, None)),
        QuestionAnswer::Skip => (Icon::X, format!("Skipped by you, {at}")),
    }
}

/// An answered line, naming what was picked when there is something to name.
fn answered(at: &str, named: Option<&str>) -> String {
    named.map_or_else(
        || format!("Answered by you, {at}"),
        |named| format!("Answered by you, {at}: {named}"),
    )
}

/// What the card shows of the person's answer so far.
pub struct Face {
    /// The option picked, on a list.
    pub picked: Option<usize>,
    /// Whether Send answer can be pressed.
    pub can_send: bool,
    /// The text field, on a question that wants text.
    pub field: Option<AnyElement>,
    /// Whether the field has focus, so its edge shows it.
    pub field_focused: bool,
    /// Each question's answer so far, on an `ask`.
    pub asked: Vec<Asked>,
    pub reduce_motion: bool,
}

/// The card for `request` as `face` has it, its buttons made to answer by `on_button` and its
/// options made to pick by `on_row`, which gets the question's place and the option's (the
/// question is 0 on any card but an `ask`). A button that cannot be pressed gets no handler.
pub fn card_face(
    p: Palette,
    request: &QuestionRequest,
    face: Face,
    on_button: &impl Fn(Button, Act) -> Button,
    on_row: &impl Fn(Stateful<Div>, usize, usize) -> Stateful<Div>,
) -> Div {
    let id = request.id();
    let lead = status_lead(
        SharedString::from(format!("question-lead-{id}")),
        p,
        SessionState::NeedsYou,
        face.reduce_motion,
    );
    let lead = chip(p, Some(lead), CHIP).text_color(rgb(p.signal));
    let body = match request.kind() {
        QuestionKind::Choose(choices) => Some(options(p, id, choices, face.picked, on_row)),
        QuestionKind::Confirm { message } => {
            (!message.is_empty()).then(|| why_line(p, message.clone()))
        }
        QuestionKind::Text { secret, .. } => face
            .field
            .map(|field| field_box(p, field, *secret, face.field_focused)),
        QuestionKind::Ask(items) => Some(ask::questions(p, id, items, face.asked, on_row)),
    };
    let secret = request.is_secret().then(|| {
        typed(div(), tokens::text::META)
            .text_color(rgb(p.text_muted))
            .child(SECRET_HINT)
    });
    let buttons =
        answers(request.kind(), face.can_send)
            .into_iter()
            .map(|(act, tone, words, enabled)| {
                let id = format!("question-{}-{id}", act.key());
                let shown = on_ground(button(p, id, words, tone, enabled), p, p.elevated);
                if enabled {
                    on_button(shown, act)
                } else {
                    shown
                }
            });
    frame(p)
        .max_w(px(MAX_W))
        .child(top(Some(lead), request.title().to_owned()))
        .children(body)
        .children(secret)
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(ACTIONS_GAP))
                .pt(px(ACTIONS_TOP))
                .children(buttons),
        )
}

/// The list of options, `picked` marked.
fn options(
    p: Palette,
    id: &str,
    choices: &[Choice],
    picked: Option<usize>,
    on_row: &impl Fn(Stateful<Div>, usize, usize) -> Stateful<Div>,
) -> Div {
    let rows = choices.iter().enumerate().map(|(at, choice)| {
        let picked = picked == Some(at);
        let row = row_frame(p, format!("question-option-{id}-{at}"), at, picked)
            .child(mark(p, picked, false))
            .child(row_words(p, choice))
            .children((at < KEYED).then(|| kbd(p, (at + 1).to_string())));
        on_row(row, 0, at)
    });
    option_list(p, rows)
}

/// The box a question's options sit in, one under the next.
fn option_list(p: Palette, rows: impl IntoIterator<Item = Stateful<Div>>) -> Div {
    div()
        .flex()
        .flex_col()
        .border_1()
        .border_color(rgb(p.border))
        .rounded(px(OPTIONS_RADIUS))
        .overflow_hidden()
        .children(rows)
}

/// The row option `at` sits in, element `id`, before its mark, words and key go in.
fn row_frame(p: Palette, id: String, at: usize, picked: bool) -> Stateful<Div> {
    div()
        .id(SharedString::from(id))
        .flex()
        .items_start()
        .gap(px(ROW_GAP))
        .px(px(ROW_PAD_X))
        .py(px(ROW_PAD_Y))
        .cursor_pointer()
        .when(at > 0, |row| row.border_t_1().border_color(rgb(p.border)))
        .when(picked, |row| row.bg(rgb(p.hover)))
        .hover(move |s| s.bg(rgb(p.hover)))
}

/// An option's label over its description.
fn row_words(p: Palette, choice: &Choice) -> Div {
    let description = choice.description.as_ref().map(|text| {
        typed(div(), DESCRIPTION)
            .text_color(rgb(p.text_muted))
            .child(text.clone())
    });
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .child(
            typed(div(), tokens::text::UI)
                .text_color(rgb(p.text))
                .child(choice.label.clone()),
        )
        .children(description)
}

/// What marks an option picked: a radio where one answer is wanted, a checkbox where several
/// are. Its column is a line of type high, so it sits level with the label.
fn mark(p: Palette, picked: bool, multi: bool) -> Div {
    let shape = if multi {
        checkbox(p, picked)
    } else {
        radio(p, picked)
    };
    div()
        .flex_none()
        .w(px(RADIO_BOX))
        .h(px(tokens::text::UI.line))
        .flex()
        .items_center()
        .justify_center()
        .child(shape)
}

/// The radio as two circles, the ring the outer one's fill showing round the inner one.
fn radio(p: Palette, picked: bool) -> Div {
    let (ring, color) = if picked {
        (RADIO_RING_PICKED, p.primary)
    } else {
        (RADIO_RING, p.border_strong)
    };
    div()
        .size(px(RADIO))
        .rounded_full()
        .bg(rgb(color))
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .size(px(RADIO - 2.0 * ring))
                .rounded_full()
                .bg(rgb(p.elevated)),
        )
}

/// The checkbox: filled with a tick once picked, else a ring drawn the way the radio's is.
fn checkbox(p: Palette, picked: bool) -> Div {
    let square = div()
        .size(px(RADIO))
        .rounded(px(CHECK_RADIUS))
        .flex()
        .items_center()
        .justify_center();
    if picked {
        square
            .bg(rgb(p.primary))
            .child(icon(Icon::Check, px(CHECK_TICK), p.on_primary))
    } else {
        square.bg(rgb(p.border_strong)).child(
            div()
                .size(px(RADIO - 2.0 * RADIO_RING))
                .rounded(px(CHECK_RADIUS - RADIO_RING))
                .bg(rgb(p.elevated)),
        )
    }
}

/// The box round the text field. A secret is set in the mono face, as a key would be.
fn field_box(p: Palette, field: AnyElement, secret: bool, focused: bool) -> Div {
    let edge = if focused { p.border_focus } else { p.border };
    let style = if secret {
        tokens::text::MONO
    } else {
        tokens::text::UI
    };
    typed(div(), style)
        .min_h(px(FIELD_H))
        .px(px(FIELD_PAD_X))
        .py(px(FIELD_PAD_Y))
        .flex()
        .items_center()
        .rounded(px(tokens::radius::CONTROL))
        .border_1()
        .border_color(rgb(edge))
        .bg(rgb(p.bg))
        .text_color(rgb(p.text))
        .when(secret, |field| field.font_family(MONO))
        .child(div().flex_1().min_w_0().child(field))
}

/// What the person has picked or typed on each open question, kept between frames.
#[derive(Default)]
pub struct Drafts {
    open: Vec<(String, Draft)>,
}

struct Draft {
    field: Field,
    /// Whether the text field has focus, from its own events.
    focused: bool,
    _subscription: Option<Subscription>,
}

enum Field {
    /// The option picked so far, and the card's focus, which the number keys need.
    Pick {
        at: Option<usize>,
        focus: FocusHandle,
    },
    Text(Entity<TextareaState>),
    /// Masked as it is typed.
    Secret(Entity<InputState>),
    Confirm,
    /// Each question's answer so far, and the card's focus, which the number keys need.
    Ask {
        slots: Vec<ask::Slot>,
        focus: FocusHandle,
    },
}

impl Drafts {
    /// Makes a draft for each question in `pending` that has none and drops the drafts of
    /// questions no longer open, and with them anything typed into them.
    pub fn sync(
        &mut self,
        pending: &[QuestionRequest],
        window: &mut Window,
        cx: &mut Context<SessionView>,
    ) {
        self.open
            .retain(|(id, _)| pending.iter().any(|request| request.id() == id));
        for request in pending {
            if self.get(request.id()).is_none() {
                let draft = Draft::new(request, window, cx);
                self.open.push((request.id().to_owned(), draft));
            }
        }
    }

    fn get(&self, id: &str) -> Option<&Draft> {
        self.open
            .iter()
            .find(|(open, _)| open == id)
            .map(|(_, d)| d)
    }

    fn get_mut(&mut self, id: &str) -> Option<&mut Draft> {
        self.open
            .iter_mut()
            .find(|(open, _)| open == id)
            .map(|(_, d)| d)
    }

    /// The answer `request` would send now: the option picked, the text typed when it is not
    /// blank, or each question's answer, once omp would take what is there.
    pub fn answer_of(&self, request: &QuestionRequest, cx: &App) -> Option<QuestionAnswer> {
        let answer = match &self.get(request.id())?.field {
            Field::Pick { at, .. } => at.map(QuestionAnswer::Pick)?,
            Field::Text(state) => typed_answer(&state.read(cx).value())?,
            Field::Secret(state) => typed_answer(&state.read(cx).value())?,
            Field::Confirm => return None,
            Field::Ask { slots, .. } => {
                QuestionAnswer::Ask(slots.iter().map(|slot| slot.answer(cx)).collect())
            }
        };
        // ch-core decides what omp takes, so the card never keeps a second copy of the rule.
        request.reply(&answer).is_ok().then_some(answer)
    }

    /// Picks option `at` of question `question` on dialog `id` (the question is 0 on any card
    /// but an `ask`), giving back the card's focus.
    pub fn pick(
        &mut self,
        id: &str,
        (question, at): (usize, usize),
        window: &mut Window,
        cx: &mut App,
    ) -> Option<FocusHandle> {
        match &mut self.get_mut(id)?.field {
            Field::Pick { at: picked, focus } => {
                *picked = Some(at);
                Some(focus.clone())
            }
            Field::Ask { slots, focus } => {
                slots.get_mut(question)?.pick(at, window, cx);
                Some(focus.clone())
            }
            Field::Text(_) | Field::Secret(_) | Field::Confirm => None,
        }
    }

    /// Notes whether the field of question `question` on dialog `id` has focus.
    pub fn note_focus(&mut self, id: &str, question: usize, focused: bool) {
        let Some(draft) = self.get_mut(id) else {
            return;
        };
        match &mut draft.field {
            Field::Ask { slots, .. } => {
                if let Some(slot) = slots.get_mut(question) {
                    slot.note_focus(focused);
                }
            }
            Field::Pick { .. } | Field::Text(_) | Field::Secret(_) | Field::Confirm => {
                draft.focused = focused;
            }
        }
    }

    /// Notes words typed for question `question` on dialog `id`, which take the place of a
    /// pick where one answer is wanted.
    pub fn note_typed(&mut self, id: &str, question: usize, cx: &App) {
        let slot = self.get_mut(id).and_then(|draft| match &mut draft.field {
            Field::Ask { slots, .. } => slots.get_mut(question),
            Field::Pick { .. } | Field::Text(_) | Field::Secret(_) | Field::Confirm => None,
        });
        if let Some(slot) = slot {
            slot.note_typed(cx);
        }
    }
}

/// `value` as an answer, unless only spaces were typed. What was typed goes as it is.
fn typed_answer(value: &str) -> Option<QuestionAnswer> {
    (!value.trim().is_empty()).then(|| QuestionAnswer::Text(value.to_owned()))
}

/// What an empty field says: omp's placeholder when it sent one, else the card's own.
pub fn placeholder_of(request: &QuestionRequest) -> String {
    match request.kind() {
        QuestionKind::Text {
            placeholder: Some(words),
            ..
        } => words.clone(),
        QuestionKind::Text {
            placeholder: None, ..
        }
        | QuestionKind::Choose(_)
        | QuestionKind::Confirm { .. }
        | QuestionKind::Ask(_) => TYPE_ANSWER.into(),
    }
}

impl Draft {
    fn new(request: &QuestionRequest, window: &mut Window, cx: &mut Context<SessionView>) -> Self {
        let (field, subscription) = match request.kind() {
            QuestionKind::Choose(_) => {
                let focus = cx.focus_handle().tab_stop(true);
                (Field::Pick { at: None, focus }, None)
            }
            QuestionKind::Confirm { .. } => (Field::Confirm, None),
            QuestionKind::Ask(items) => {
                let slots = items
                    .iter()
                    .enumerate()
                    .map(|(at, item)| ask::Slot::new(item, (request.id(), at), window, cx))
                    .collect();
                let focus = cx.focus_handle().tab_stop(true);
                (Field::Ask { slots, focus }, None)
            }
            QuestionKind::Text {
                placeholder: _,
                prefill,
                secret: true,
            } => {
                let placeholder = placeholder_of(request);
                let prefill = prefill.clone().unwrap_or_default();
                let state = cx.new(|cx| {
                    InputState::new(window, cx)
                        .masked(true)
                        .placeholder(placeholder)
                        .default_value(prefill)
                        .submit_on_enter(true)
                });
                let subscription = listen(&state, request.id(), 0, window, cx);
                (Field::Secret(state), Some(subscription))
            }
            QuestionKind::Text {
                placeholder: _,
                prefill,
                secret: false,
            } => {
                let placeholder = placeholder_of(request);
                let prefill = prefill.clone().unwrap_or_default();
                let state = cx.new(|cx| {
                    TextareaState::new(window, cx)
                        .placeholder(placeholder)
                        .default_value(prefill)
                        .auto_grow(1, FIELD_ROWS)
                        .submit_on_enter(true)
                });
                let subscription = listen(&state, request.id(), 0, window, cx);
                (Field::Text(state), Some(subscription))
            }
        };
        Self {
            field,
            focused: false,
            _subscription: subscription,
        }
    }

    fn element(&self) -> Option<AnyElement> {
        match &self.field {
            Field::Text(state) => Some(Textarea::new(state).into_any_element()),
            Field::Secret(state) => Some(Input::new(state).into_any_element()),
            Field::Pick { .. } | Field::Confirm | Field::Ask { .. } => None,
        }
    }

    fn picked(&self) -> Option<usize> {
        match &self.field {
            Field::Pick { at, .. } => *at,
            Field::Text(_) | Field::Secret(_) | Field::Confirm | Field::Ask { .. } => None,
        }
    }

    fn asked(&self) -> Vec<Asked> {
        match &self.field {
            Field::Ask { slots, .. } => slots.iter().map(ask::Slot::asked).collect(),
            Field::Pick { .. } | Field::Text(_) | Field::Secret(_) | Field::Confirm => Vec::new(),
        }
    }
}

/// Hands the events of question `question`'s field on dialog `id` to the session view.
fn listen<T: gpui_kit::EventEmitter<InputEvent>>(
    state: &Entity<T>,
    id: &str,
    question: usize,
    window: &mut Window,
    cx: &mut Context<SessionView>,
) -> Subscription {
    let id = id.to_owned();
    cx.subscribe_in(state, window, move |this, _, event: &InputEvent, _, cx| {
        this.on_question_field(&id, question, event, cx);
    })
}

/// The cards of the questions in `pending`, each answering through the session view. A
/// question with no draft yet has no card until the next frame makes one.
pub fn question_cards(
    p: Palette,
    pending: &[QuestionRequest],
    drafts: &Drafts,
    reduce_motion: bool,
    cx: &Context<SessionView>,
) -> Vec<Div> {
    pending
        .iter()
        .filter_map(|request| {
            let draft = drafts.get(request.id())?;
            Some(live_card(p, request, drafts, draft, reduce_motion, cx))
        })
        .collect()
}

/// The shadow a list card takes once the keyboard reaches it: the focus ring, then the card's
/// own drop shadow.
pub fn focused(p: Palette) -> Vec<BoxShadow> {
    let mut ring = focus_ring_at(p, p.bg, tokens::focus::OFFSET);
    ring.extend(drop_shadows(&p.shadow));
    ring
}

fn live_card(
    p: Palette,
    request: &QuestionRequest,
    drafts: &Drafts,
    draft: &Draft,
    reduce_motion: bool,
    cx: &Context<SessionView>,
) -> Div {
    let id = request.id().to_owned();
    let face = Face {
        picked: draft.picked(),
        can_send: drafts.answer_of(request, cx).is_some(),
        field: draft.element(),
        field_focused: draft.focused,
        asked: draft.asked(),
        reduce_motion,
    };
    let on_button = |shown: Button, act: Act| {
        let id = id.clone();
        shown.on_click(
            cx.listener(move |this: &mut SessionView, _: &ClickEvent, _, cx| {
                this.question_act(&id, act, cx);
            }),
        )
    };
    let on_row = |row: Stateful<Div>, question: usize, at: usize| {
        let id = id.clone();
        row.on_click(
            cx.listener(move |this: &mut SessionView, _: &ClickEvent, window, cx| {
                this.pick_option(&id, (question, at), window, cx);
            }),
        )
    };
    let card = card_face(p, request, face, &on_button, &on_row);
    let (Field::Pick { focus, .. } | Field::Ask { focus, .. }) = &draft.field else {
        return card;
    };
    let ring = focused(p);
    let held = focus.clone();
    card.track_focus(focus)
        .focus_visible(move |s| s.shadow(ring))
        .on_key_down(cx.listener(
            move |this: &mut SessionView, event: &KeyDownEvent, window, cx| {
                // Keys typed into an `ask` field reach the card too: only its own focus answers.
                if !held.is_focused(window) {
                    return;
                }
                let keys = &event.keystroke;
                if keys.modifiers.modified() {
                    return;
                }
                if this.question_key(&id, &keys.key, window, cx) {
                    cx.stop_propagation();
                }
            },
        ))
}

#[cfg(test)]
mod tests;
