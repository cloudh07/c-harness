//! A Copy button that puts its text on the clipboard and says `Copied` for a moment.

use std::time::Duration;

use ch_ui::Palette;
use ch_ui::tokens::{self, ControlSize};
use gpui_kit::{
    ClickEvent, ClipboardItem, Context, IntoElement, Render, SharedString, Task, Window,
};

use crate::widgets::{Tone, copy_button};

/// A Copy button for one piece of text. It shows `Copied` for [`tokens::motion::DONE_MS`] after
/// each press, then goes back to rest. A second press starts the time again.
pub struct CopyButton {
    id: &'static str,
    palette: Palette,
    text: SharedString,
    tone: Tone,
    size: ControlSize,
    /// Held while the button says `Copied`. It clears itself when the time is up; a new press
    /// replaces it, and dropping the old task cancels it.
    reset: Option<Task<()>>,
}

impl CopyButton {
    pub fn new(
        id: &'static str,
        palette: Palette,
        text: impl Into<SharedString>,
        tone: Tone,
        size: ControlSize,
    ) -> Self {
        Self {
            id,
            palette,
            text: text.into(),
            tone,
            size,
            reset: None,
        }
    }

    fn copy(&mut self, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(self.text.to_string()));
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

impl Render for CopyButton {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        copy_button(
            self.palette,
            self.id,
            self.tone,
            self.size,
            self.reset.is_some(),
            true,
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.copy(cx)))
    }
}
