//! Whether the transcript keeps up with new output or stays where the person is reading.

use std::time::Duration;

use ch_core::{SessionState, ToolStatus};
use gpui_kit::{
    Animation, AnimationExt, App, BoxShadow, ClickEvent, Context, Div, FocusHandle, Hsla,
    InteractiveElement, IntoElement, KeyDownEvent, ParentElement, ScrollEvent, ScrollHandle,
    SharedString, StatefulInteractiveElement, Styled, div, ease_out_quint, point, px, rgb,
};

use super::anchor::{Anchor, Keyed};
use super::{CONTENT_WIDTH, Phase, SessionView};
use crate::assets::Icon;
use crate::driver::Driver;
use crate::panels;
use crate::view_model::last_chars;
use crate::widgets::{Tone, icon_text_button};

/// How far from the end, in pixels, still counts as back at the end when scrolling down.
const AT_END: f32 = 24.0;
const JUMP_FADE: Duration = Duration::from_millis(180);
const JUMP_LABEL: &str = "Jump to latest";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Following,
    /// The person scrolled away from the end. `unseen` is set once more output arrives.
    Reading {
        unseen: bool,
    },
}

/// Distances are from the end of the transcript, after the scroll.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Event {
    ScrolledUp(f32),
    ScrolledDown(f32),
    Output,
    Latest,
}

impl Mode {
    fn next(self, event: Event) -> Mode {
        match (self, event) {
            (_, Event::Latest) => Mode::Following,
            (Mode::Following, Event::ScrolledUp(from_end)) if from_end > 0.0 => {
                Mode::Reading { unseen: false }
            }
            (Mode::Reading { .. }, Event::ScrolledDown(from_end)) if from_end <= AT_END => {
                Mode::Following
            }
            (Mode::Reading { .. }, Event::Output) => Mode::Reading { unseen: true },
            (mode, _) => mode,
        }
    }

    fn after_pump(self, before: Shown, after: Shown) -> Mode {
        if before == after {
            self
        } else {
            self.next(Event::Output)
        }
    }
}

/// A cheap fingerprint of what the thread shows. The late-reply note, the runner log and usage
/// rows live on the driver, earlier turns and the note on hidden ones load above the reader, and
/// the working line and approvals are status rather than output, so none of them count. The
/// disconnected banner does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Shown {
    disconnected: bool,
    review: bool,
    reply: usize,
    tools: usize,
    tools_done: usize,
    entries: usize,
    failure: Option<usize>,
    retry: Option<(Option<u32>, usize)>,
    diff: Option<usize>,
    turn_diff: Option<(u32, Option<u32>)>,
    landing: Option<usize>,
    empty_run: bool,
}

impl Shown {
    pub(super) fn of(driver: &Driver) -> Self {
        let session = driver.session();
        let tools = session.tool_calls();
        Shown {
            disconnected: super::disconnected(driver),
            review: session.state() == SessionState::NeedsReview,
            reply: driver.reply().len(),
            tools: tools.len(),
            tools_done: tools
                .iter()
                .filter(|tool| tool.status != ToolStatus::Running)
                .count(),
            entries: session.warnings().len() + session.notices().len() + session.evidence().len(),
            failure: session.failure().map(|failure| failure.message.len()),
            retry: session
                .retrying()
                .map(|retry| (retry.attempt, retry.reason.len())),
            diff: session.last_diff().map(|diff| diff.patch.len()),
            turn_diff: session.turn_diff().map(|diff| (diff.from, diff.to)),
            landing: session.landing().map(|landing| landing.commit.len()),
            empty_run: session.run_was_empty() && session.checkpoints_on(),
        }
    }
}

/// GPUI has already moved the offset when a scroll listener runs, but clamps it only at the
/// next layout, so the clamp happens here.
fn from_end(offset_y: f32, max_y: f32) -> f32 {
    max_y + offset_y.clamp(-max_y, 0.0)
}

/// A positive `dy` scrolls toward earlier output. The thread only scrolls up and down, so a
/// sideways scroll, with `dy` at zero, changes nothing.
fn scrolled(dy: f32, offset_y: f32, max_y: f32) -> Option<Event> {
    let from_end = from_end(offset_y, max_y);
    if dy > 0.0 {
        Some(Event::ScrolledUp(from_end))
    } else if dy < 0.0 {
        Some(Event::ScrolledDown(from_end))
    } else {
        None
    }
}

/// A held reply start is kept until this much text follows it.
const HOLD_CHARS: usize = 2 * panels::SHOWN_CHARS;

/// Where the shown part of a long reply starts while the person reads: `None` when following.
/// A start that still fits is kept, so the shown text does not slide up under the reader.
fn held_after(reading: bool, held: Option<usize>, reply: &str) -> Option<usize> {
    if !reading {
        return None;
    }
    held.filter(|&start| fits(reply, start))
        .or_else(|| Some(cut(reply)))
}

fn fits(reply: &str, start: usize) -> bool {
    reply
        .get(start..)
        .is_some_and(|shown| shown.chars().nth(HOLD_CHARS).is_none())
}

/// Where the last [`panels::SHOWN_CHARS`] characters start.
fn cut(reply: &str) -> usize {
    reply.len() - last_chars(reply, panels::SHOWN_CHARS).0.len()
}

/// The part of the reply on screen and whether its start is cut off.
fn clip(reply: &str, held: Option<usize>) -> (&str, bool) {
    match held {
        Some(start) if fits(reply, start) => (&reply[start..], start > 0),
        _ => last_chars(reply, panels::SHOWN_CHARS),
    }
}

pub(super) struct Follow {
    mode: Mode,
    scroll: ScrollHandle,
    focus: FocusHandle,
    anchor: Anchor,
    held: Option<usize>,
}

impl Follow {
    pub(super) fn new(cx: &App) -> Self {
        Follow {
            mode: Mode::Following,
            scroll: ScrollHandle::new(),
            focus: cx.focus_handle(),
            anchor: Anchor::default(),
            held: None,
        }
    }

    /// Called around a pump with what the thread showed before and after it.
    pub(super) fn saw(&mut self, before: Shown, after: Shown) {
        self.mode = self.mode.after_pump(before, after);
    }

    /// Called before a pump with the reply as it is on screen.
    pub(super) fn hold(&mut self, reply: &str) {
        self.held = held_after(self.mode != Mode::Following, self.held, reply);
    }

    /// The current reply as the thread shows it.
    pub(super) fn clip<'r>(&self, reply: &'r str) -> (&'r str, bool) {
        clip(reply, self.held)
    }

    /// A thread row the view holds still while the person reads.
    pub(super) fn row(&self, key: impl Into<SharedString>, child: impl IntoElement) -> Keyed {
        self.anchor.row(key, child)
    }

    /// A session opened or a prompt went out: go to the end.
    pub(super) fn reset(&mut self) {
        self.apply(Event::Latest);
        self.held = None;
    }

    fn apply(&mut self, event: Event) -> bool {
        let next = self.mode.next(event);
        let changed = next != self.mode;
        self.mode = next;
        changed
    }
}

impl SessionView {
    /// The scrolling thread. It stays at the end while following and offers a way back once
    /// the person has scrolled away and more arrived.
    pub(super) fn transcript(&self, cx: &mut Context<Self>) -> Div {
        let live = matches!(self.phase, Phase::Live(_));
        if live && self.follow.mode == Mode::Following {
            self.follow.scroll.scroll_to_bottom();
        }
        let behind = live && self.follow.mode == (Mode::Reading { unseen: true });
        let hold = live && self.follow.mode != Mode::Following;
        let thread = div()
            .id("session-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.follow.scroll)
            .on_scroll(cx.listener(|this, event: &ScrollEvent, window, cx| {
                let dy = f32::from(event.delta.pixel_delta(window.line_height()).y);
                let scroll = &this.follow.scroll;
                let offset = f32::from(scroll.offset().y);
                let max = f32::from(scroll.max_offset().y);
                if let Some(event) = scrolled(dy, offset, max)
                    && this.follow.apply(event)
                {
                    cx.notify();
                }
            }))
            .child(
                div()
                    .mx_auto()
                    .w_full()
                    .max_w(px(CONTENT_WIDTH))
                    .px_6()
                    .py_6()
                    .child(self.body(cx)),
            );
        div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .track_focus(&self.follow.focus)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                let keys = &event.keystroke;
                if keys.key == "end"
                    && !keys.modifiers.modified()
                    && this.follow.apply(Event::Latest)
                {
                    cx.notify();
                }
            }))
            .child(self.follow.anchor.area(&self.follow.scroll, hold, thread))
            .children(behind.then(|| self.jump_to_latest(cx)))
    }

    fn jump_to_latest(&self, cx: &mut Context<Self>) -> Div {
        let p = self.palette;
        let ring: Hsla = rgb(p.accent).into();
        let button = icon_text_button(
            p,
            "jump-latest",
            Icon::ChevronDown,
            JUMP_LABEL,
            Tone::Plain,
            true,
        )
        .accessibility_label(JUMP_LABEL)
        .focus_visible(move |s| {
            s.border_color(ring).shadow(vec![BoxShadow {
                color: ring,
                offset: point(px(0.0), px(0.0)),
                blur_radius: px(0.0),
                spread_radius: px(2.0),
                inset: false,
            }])
        })
        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
            this.follow.reset();
            this.follow.focus.focus(window, cx);
            cx.notify();
        }));
        div()
            .absolute()
            .bottom_3()
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .child(button.with_animation(
                "jump-latest-in",
                Animation::new(JUMP_FADE).with_easing(ease_out_quint()),
                Styled::opacity,
            ))
    }
}

#[cfg(test)]
mod tests;
