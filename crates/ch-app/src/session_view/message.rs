//! The callout over the composer: what the last action came to, until the person puts it away.

use gpui_kit::{ClickEvent, Context, Div, ParentElement, Styled, div};

use super::SessionView;
use crate::assets::Icon;
use crate::settings::Problem;
use crate::widgets::{Callout, Tone, callout, card_fill, icon_button, on_ground};

const FINISH_SETTINGS: &str = "Finish Settings first.";

/// What the last action came to. It stays until put away, except the one about Settings, which
/// follows them as they change. Each kind is its own variant, so no other message is ever taken
/// for the one about Settings because of how its words begin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Message {
    /// The action worked, such as a saved transcript.
    Done(String),
    /// The action did not work. The words say why and what to do.
    Failed(String),
    /// Settings miss what a session needs. The words list it.
    Settings(String),
}

impl Message {
    /// The message about Settings, listing what they still miss.
    pub(super) fn settings(problems: &[Problem]) -> Self {
        Message::Settings(finish_settings(problems))
    }

    /// The message once Settings change. Only the one about Settings follows them: it lists what
    /// is still missing and goes once nothing is. The others are about the session, such as a
    /// stop at the cost cap, and stay until dismissed.
    pub(super) fn after_settings(message: Option<Self>, problems: &[Problem]) -> Option<Self> {
        match message {
            Some(Message::Settings(_)) => (!problems.is_empty()).then(|| Self::settings(problems)),
            other => other,
        }
    }

    /// The kind of callout it is drawn as, and its words.
    fn callout(&self) -> (Callout, &str) {
        match self {
            Message::Done(text) => (Callout::Note, text),
            Message::Failed(text) => (Callout::Error, text),
            Message::Settings(text) => (Callout::Warning, text),
        }
    }
}

/// What Settings still miss, as one run of sentences.
fn list(problems: &[Problem]) -> String {
    problems
        .iter()
        .map(|p| p.message.as_str())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The words a callout about Settings uses: the request, then what is missing.
pub(super) fn finish_settings(problems: &[Problem]) -> String {
    format!("{FINISH_SETTINGS} {}", list(problems))
}

impl SessionView {
    /// The last message as a callout, with a button to put it away.
    pub(super) fn message_callout(&self, cx: &mut Context<Self>) -> Option<Div> {
        let p = self.palette;
        let (kind, text) = self.message.as_ref()?.callout();
        Some(
            div()
                .relative()
                .child(callout(p, kind, text.to_string()).pr_10())
                .child(
                    div().absolute().top_2().right_2().child(
                        on_ground(
                            icon_button(p, "dismiss", Icon::X, "Dismiss", Tone::Ghost, true),
                            p,
                            card_fill(p),
                        )
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _, cx| {
                                this.message = None;
                                cx.notify();
                            },
                        )),
                    ),
                ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;

    #[test]
    fn problem_lists_read_as_sentences() {
        let problems = Settings::default().problems();
        assert!(!problems.is_empty(), "{problems:?}");
        let text = list(&problems);
        assert!(text.contains("repository"), "{text}");
    }

    #[test]
    fn saving_settings_keeps_a_message_about_the_session() {
        let capped = Some(Message::Failed(
            "Stopped at your cost cap of $0.29.".to_string(),
        ));
        assert_eq!(Message::after_settings(capped.clone(), &[]), capped);
        let saved = Some(Message::Done("Saved the transcript.".to_string()));
        assert_eq!(Message::after_settings(saved.clone(), &[]), saved);
        assert_eq!(Message::after_settings(None, &[]), None);
    }

    #[test]
    fn a_failure_that_begins_like_the_settings_message_is_not_taken_for_it() {
        let failed = Some(Message::Failed(format!(
            "{FINISH_SETTINGS} The runner left no record of why."
        )));
        assert_eq!(
            Message::after_settings(failed.clone(), &[]),
            failed,
            "only the Settings message goes when Settings are complete"
        );
    }

    #[test]
    fn the_settings_message_follows_settings() {
        let problems = Settings {
            runner: String::new(),
            ..Settings::default()
        }
        .problems();
        assert!(problems.len() > 1, "{problems:?}");
        let shown = Some(Message::settings(&problems));
        assert_eq!(
            Message::after_settings(shown.clone(), &[]),
            None,
            "all fixed"
        );
        let left = &problems[..1];
        assert_eq!(
            Message::after_settings(shown, left),
            Some(Message::Settings(finish_settings(left))),
            "one left"
        );
    }

    #[test]
    fn each_message_is_drawn_as_the_callout_its_kind_calls_for() {
        let done = Message::Done("Transcript saved.".to_string());
        assert_eq!(done.callout(), (Callout::Note, "Transcript saved."));
        let failed = Message::Failed("The runner is gone.".to_string());
        assert_eq!(failed.callout(), (Callout::Error, "The runner is gone."));
        let settings = Message::settings(&Settings::default().problems());
        assert_eq!(settings.callout().0, Callout::Warning);
        assert!(settings.callout().1.starts_with(FINISH_SETTINGS));
    }
}
