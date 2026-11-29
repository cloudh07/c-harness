//! A Copy button that puts its text on the clipboard and says `Copied` for a moment.

use std::time::Duration;

use ch_ui::Palette;
use ch_ui::tokens::{self, ControlSize};
use gpui_kit::{
    App, ClipboardItem, Context, ElementId, IntoElement, RenderOnce, SharedString, Task, Window,
};

use crate::widgets::{Tone, copy_button, shown_on_hover};

/// A Copy button for one piece of text. It shows `Copied` for [`tokens::motion::DONE_MS`] after
/// each press, then goes back to rest; a second press starts the time again. The button keeps
/// that moment under its id for as long as it is drawn, so any view can hold one, a reply's
/// code block as much as the gallery.
#[derive(IntoElement)]
pub struct CopyButton {
    id: ElementId,
    palette: Palette,
    text: SharedString,
    tone: Tone,
    size: ControlSize,
    enabled: bool,
    hover_group: Option<&'static str>,
}

impl CopyButton {
    pub fn new(
        id: impl Into<ElementId>,
        palette: Palette,
        text: impl Into<SharedString>,
        tone: Tone,
        size: ControlSize,
    ) -> Self {
        Self {
            id: id.into(),
            palette,
            text: text.into(),
            tone,
            size,
            enabled: true,
            hover_group: None,
        }
    }

    /// A Copy that waits when `enabled` is false, as a code block's does until its closing
    /// fence arrives.
    pub fn enabled(self, enabled: bool) -> Self {
        Self { enabled, ..self }
    }

    /// Keeps the button out of sight until the pointer is over `group`, as a finished reply's
    /// Copy does, except while it says `Copied`.
    pub fn shown_on_hover(self, group: &'static str) -> Self {
        Self {
            hover_group: Some(group),
            ..self
        }
    }
}

/// The moment a Copy button says `Copied`.
#[derive(Default)]
struct Copied {
    /// Held while the button says `Copied`. It clears itself when the time is up; a new press
    /// replaces it, and dropping the old task cancels it.
    reset: Option<Task<()>>,
}

impl Copied {
    fn start(&mut self, cx: &mut Context<Self>) {
        let wait = Duration::from_millis(tokens::motion::DONE_MS);
        self.reset = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            // Fails only when the button is gone, and then there is no face to put back.
            let _ = this.update(cx, |this, cx| {
                this.reset = None;
                cx.notify();
            });
        }));
        cx.notify();
    }
}

impl RenderOnce for CopyButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            id,
            palette: p,
            text,
            tone,
            size,
            enabled,
            hover_group,
        } = self;
        let state = window.use_keyed_state(id.clone(), cx, |_, _| Copied::default());
        let copied = state.read(cx).reset.is_some();
        let button = copy_button(p, id, tone, size, copied, enabled);
        let button = match hidden_under(hover_group, copied) {
            Some(group) => shown_on_hover(button, p, group),
            None => button,
        };
        if !enabled {
            return button;
        }
        button.on_click(move |_, _, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(text.to_string()));
            state.update(cx, Copied::start);
        })
    }
}

/// The group a Copy hides under until hover. One that says `Copied` stays in sight for its two
/// seconds, so the word is read even when the pointer has already moved on.
fn hidden_under(group: Option<&'static str>, copied: bool) -> Option<&'static str> {
    group.filter(|_| !copied)
}

#[cfg(test)]
mod tests {
    use super::hidden_under;

    #[test]
    fn a_copy_shown_on_hover_stays_in_sight_while_it_says_copied() {
        assert_eq!(hidden_under(Some("reply"), false), Some("reply"));
        assert_eq!(hidden_under(Some("reply"), true), None);
    }

    #[test]
    fn a_copy_with_no_hover_group_is_always_in_sight() {
        assert_eq!(hidden_under(None, false), None);
        assert_eq!(hidden_under(None, true), None);
    }
}
