//! The prompt box at the bottom of the screen, filled from the session. The card itself and
//! the rules for what it takes live in [`crate::composer_card`], which the gallery draws too.

use gpui_kit::base::Textarea;
use gpui_kit::base::input::InputEditorStyle;
use gpui_kit::{ClickEvent, Context, Div, IntoElement, Window};

use super::{OpenSettings, Phase, SessionView};
use crate::composer_card::{self as card, Shape, Status, StopRun};
use crate::view_model::branch_for;
use crate::widgets::{Run, hsla, prompt_chip};

impl SessionView {
    /// Where the session stands, as the composer and the top bar's Stop read it.
    pub(super) fn composer_status(&self) -> Status {
        match &self.phase {
            Phase::Live(live) => {
                let driver = &live.driver;
                Status::Live(card::Live {
                    hold: card::hold(
                        driver.closed(),
                        driver.restoring(),
                        driver.saving_checkpoint(),
                        driver.held_at_cap(),
                    ),
                    state: driver.session().state(),
                    can_prompt: driver.can_prompt(),
                    stopping: driver.stopping(),
                })
            }
            Phase::Launching { .. } => Status::Launching,
            Phase::Resuming { .. } => Status::Resuming,
            Phase::Empty | Phase::LaunchFailed { .. } => Status::New {
                ready: !self.needs_setup(),
            },
        }
    }

    /// Brings the field in line with what the composer takes: its placeholder, the faint
    /// colour the board paints it in, and whether it can be typed in at all.
    fn sync_prompt(&self, shown: &Shape, window: &mut Window, cx: &mut Context<Self>) {
        let faint = hsla(self.palette.text_faint);
        let usable = shown.takes.usable();
        self.prompt.update(cx, |state, cx| {
            state.set_editor_style(InputEditorStyle {
                muted_foreground: faint,
                ..InputEditorStyle::default()
            });
            // Setting a placeholder always redraws the field, so only a new one is set.
            if state.presentation().placeholder() != &shown.placeholder {
                state.set_placeholder(shown.placeholder.clone(), window, cx);
            }
            state.set_disabled(!usable, cx);
        });
    }

    pub(super) fn composer(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.palette;
        let status = self.composer_status();
        let shown = card::shape(status);
        self.sync_prompt(&shown, window, cx);
        let takes = shown.takes;
        let (draft, focused) = {
            let state = self.prompt.read(cx);
            (
                state.value(),
                state.presentation().focus_handle().is_focused(window),
            )
        };
        let has_draft = !draft.trim().is_empty();

        let suggestions = (status == Status::New { ready: true } && !has_draft).then(|| {
            let chips = card::SUGGESTIONS.iter().enumerate().map(|(i, &text)| {
                prompt_chip(p, ("suggest", i), text, Run::Ready).on_click(cx.listener(
                    move |this, _: &ClickEvent, _, cx| {
                        this.launch(text.to_owned());
                        cx.notify();
                    },
                ))
            });
            card::suggestions(p, chips).into_any_element()
        });
        let mode = card::mode_button(p, self.settings.approval_mode, takes.usable())
            .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(OpenSettings)));
        let model = card::model_button(p, self.settings.model.trim(), takes.model_enabled())
            .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(OpenSettings)));
        let action = if takes.esc_stops() {
            card::stop_button(p)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.stop(cx)))
                .into_any_element()
        } else {
            card::send_button(p, takes.can_send(&draft))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.submit(window, cx)))
                .into_any_element()
        };
        let (place, _) = self.place();
        let branch = self.session_id().map(branch_for);
        let at = card::place_words(Some(&place.repo), branch.as_deref());
        let tray = card::tray(p, at.as_deref(), &card::keys(&shown, has_draft));

        card::composer(
            p,
            card::look(takes, focused),
            card::Slots {
                field: Textarea::new(&self.prompt).into_any_element(),
                attachments: None,
                suggestions,
                attach: None,
                mode: mode.into_any_element(),
                model: model.into_any_element(),
                action,
                tray: tray.into_any_element(),
            },
        )
    }

    /// Esc stops a run while the composer offers Stop, and is handed on otherwise.
    pub(super) fn on_stop_run(&mut self, _: &StopRun, _: &mut Window, cx: &mut Context<Self>) {
        if card::shape(self.composer_status()).takes.esc_stops() {
            self.stop(cx);
        } else {
            cx.propagate();
        }
    }
}
