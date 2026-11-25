//! The segmented control: a short row of choices on a track, with a raised thumb under the one
//! picked.
//!
//! At rest the picked choice paints the thumb itself, so a control that has not moved needs no
//! measuring and no extra layer. When the pick changes, the thumb is drawn on its own under the
//! row and slides from where it was to where the new choice was last laid out, on
//! [`motion::THUMB`], a curve that overshoots a little and settles. When the system asks for less
//! motion the thumb jumps.
//!
//! Only the picked choice takes focus, so Tab stops once on the control. Left and right move the
//! pick and wrap at the ends.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use ch_ui::Palette;
use ch_ui::ring::SM;
use ch_ui::tokens::{self, motion};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    Bounds, BoxShadow, ClickEvent, Context, Div, ElementId, EventEmitter, FocusHandle, FontWeight,
    InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Pixels, Render, Role,
    SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div, px, rgb,
};

use crate::button_look::Shown;
use crate::ring::ring;
use crate::widgets::{drop_shadows, focus_ring_at};

/// Between the track's edge and a choice, all round.
const PAD: f32 = (tokens::height::SEGMENTED - tokens::height::SEGMENT) / 2.0;
/// A choice's side padding, from the board. It falls between two steps of the space scale.
const CHOICE_PAD_X: f32 = 10.0;
/// The choice a held specimen shows hover, press and loading on: the first one not picked.
const HELD: usize = 1;

/// Which way an arrow key moves the pick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Dir {
    Back,
    On,
}

/// The way `key` moves the pick, if it is one of the arrow keys the control answers.
fn dir_of(key: &str) -> Option<Dir> {
    match key {
        "left" => Some(Dir::Back),
        "right" => Some(Dir::On),
        _ => None,
    }
}

/// The choice an arrow key picks from `picked` among `len` choices, wrapping at the ends. `None`
/// when there is nothing to pick.
fn step(picked: usize, len: usize, dir: Dir) -> Option<usize> {
    let last = len.checked_sub(1)?;
    let at = picked.min(last);
    Some(match dir {
        Dir::Back if at == 0 => last,
        Dir::Back => at - 1,
        Dir::On if at == last => 0,
        Dir::On => at + 1,
    })
}

/// Where a choice sits in the row: its left edge from the row's start, and its width.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Span {
    x: f32,
    w: f32,
}

impl Span {
    /// `t` of the way from this span to `to`. The thumb's curve takes `t` past 1 on the way, so
    /// the thumb overshoots; its width never goes below zero.
    fn toward(self, to: Span, t: f32) -> Span {
        Span {
            x: self.x + (to.x - self.x) * t,
            w: (self.w + (to.w - self.w) * t).max(0.0),
        }
    }
}

/// The spans of laid-out choices, measured from the first one's left edge.
fn spans(bounds: &[Bounds<Pixels>]) -> Vec<Span> {
    let Some(first) = bounds.first() else {
        return Vec::new();
    };
    let start = f32::from(first.origin.x);
    bounds
        .iter()
        .map(|b| Span {
            x: f32::from(b.origin.x) - start,
            w: f32::from(b.size.width),
        })
        .collect()
}

/// A thumb on its way: where it set off from, and when.
#[derive(Clone, Copy, Debug)]
struct Slide {
    from: Span,
    started: Instant,
}

/// How much of a slide's time has gone by, from 0 to 1.
fn share(elapsed: Duration) -> f32 {
    let total = Duration::from_millis(motion::THUMB.ms).as_secs_f32();
    (elapsed.as_secs_f32() / total).min(1.0)
}

/// Where the thumb is `elapsed` into a slide from `from` to `to`, and whether it is still moving.
fn thumb_at(from: Span, to: Span, elapsed: Duration) -> (Span, bool) {
    let x = share(elapsed);
    (from.toward(to, motion::THUMB.at(x)), x < 1.0)
}

/// Where a new slide sets off from: where the thumb is now, mid-slide toward `at` or resting on it.
fn set_off(slide: Option<Slide>, at: Span, now: Instant) -> Span {
    slide.map_or(at, |s| {
        thumb_at(s.from, at, now.saturating_duration_since(s.started)).0
    })
}

/// The track every choice sits on.
fn track(p: Palette, id: impl Into<ElementId>) -> Stateful<Div> {
    div()
        .id(id)
        .relative()
        .flex()
        .p(px(PAD))
        .rounded(px(tokens::radius::CONTROL))
        .bg(rgb(p.track))
        .role(Role::TabList)
}

/// One choice: its label, with a ring before it while the content behind it is still coming.
fn choice(p: Palette, index: usize, label: SharedString, loading: bool, picked: bool) -> Div {
    let style = tokens::text::LABEL_SMALL;
    let color = if picked { p.text } else { p.text_muted };
    div()
        .h(px(tokens::height::SEGMENT))
        .px(px(CHOICE_PAD_X))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(tokens::space::ICON_GAP))
        .rounded(px(tokens::radius::SMALL))
        .text_size(px(style.size))
        .line_height(px(style.line))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(color))
        .when(loading, |d| d.child(ring(("loading", index), SM, color)))
        .child(label)
}

/// The shadows under the thumb: the focus ring when it shows, then the thumb's own. The ring's
/// gap is the track's color, which is what shows around the thumb.
fn thumb_shadows(p: Palette, focused: bool) -> Vec<BoxShadow> {
    let ring = if focused {
        focus_ring_at(p, p.track, tokens::focus::SEGMENT_OFFSET)
    } else {
        Vec::new()
    };
    [ring, drop_shadows(&[p.thumb_shadow])].concat()
}

/// The thumb at rest, painted by the picked choice.
fn raise<S: Styled>(s: S, p: Palette, focused: bool) -> S {
    s.bg(rgb(p.thumb)).shadow(thumb_shadows(p, focused))
}

/// The control held in one state for the gallery, with its first choice picked. Hover, press and
/// loading show on the second choice, the first one not picked; focus shows on the picked one.
pub fn specimen(
    p: Palette,
    id: impl Into<ElementId>,
    labels: &[&'static str],
    shown: Shown,
) -> Stateful<Div> {
    let row = labels
        .iter()
        .enumerate()
        .fold(div().flex(), |row, (i, label)| {
            let picked = i == 0;
            let loading = shown == Shown::Loading && i == HELD;
            let base = choice(p, i, (*label).into(), loading, picked);
            let base = if picked {
                raise(base, p, shown == Shown::Focused)
            } else {
                base
            };
            row.child(match shown {
                Shown::Hover if i == HELD => base.text_color(rgb(p.text)),
                Shown::Pressed if i == HELD => base.bg(rgb(p.active)).text_color(rgb(p.text)),
                _ => base,
            })
        });
    track(p, id)
        .when(shown == Shown::Disabled, |t| {
            t.opacity(tokens::disabled::OPACITY)
        })
        .child(row)
}

/// Emitted when a click or an arrow key picks another choice, with that choice's index.
pub struct Picked(pub usize);

/// Where a control asked to start on `index` starts: the last choice when `index` is past the
/// end, and the first when there are none.
fn first_pick(index: usize, len: usize) -> usize {
    index.min(len.saturating_sub(1))
}

/// A segmented control that can be used: it answers clicks and the arrow keys, and its thumb
/// slides to the new pick.
pub struct Segmented {
    id: ElementId,
    /// What the choices are choices of, for assistive technology.
    label: SharedString,
    choices: Vec<SharedString>,
    picked: usize,
    palette: Palette,
    focus: FocusHandle,
    /// Where each choice was last laid out, written each time the row is prepainted.
    laid_out: Rc<RefCell<Vec<Span>>>,
    slide: Option<Slide>,
}

impl Segmented {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        choices: impl IntoIterator<Item = &'static str>,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Self {
        Segmented {
            id: id.into(),
            label: label.into(),
            choices: choices.into_iter().map(SharedString::from).collect(),
            picked: 0,
            palette,
            focus: cx.focus_handle().tab_stop(true),
            laid_out: Rc::default(),
            slide: None,
        }
    }

    /// Starts with `index` picked instead of the first choice; past the end picks the last.
    pub fn picking(mut self, index: usize) -> Self {
        self.picked = first_pick(index, self.choices.len());
        self
    }

    pub fn set_palette(&mut self, palette: Palette, cx: &mut Context<Self>) {
        self.palette = palette;
        cx.notify();
    }

    /// Picks `index` and moves focus to it. The thumb slides there from wherever it is now,
    /// unless motion is reduced or the row has not been laid out yet.
    fn pick(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        if index == self.picked || index >= self.choices.len() {
            return;
        }
        let now = Instant::now();
        let from = self.laid_out.borrow().get(self.picked).copied();
        self.slide = from.filter(|_| !cx.reduce_motion()).map(|at| Slide {
            from: set_off(self.slide, at, now),
            started: now,
        });
        self.picked = index;
        cx.emit(Picked(index));
        cx.notify();
    }

    /// Where the thumb is drawn this frame while it slides; `None` once it has settled.
    fn sliding(&mut self, window: &Window) -> Option<Span> {
        let slide = self.slide?;
        let to = self.laid_out.borrow().get(self.picked).copied();
        let moving = to.map(|to| thumb_at(slide.from, to, slide.started.elapsed()));
        if let Some((at, true)) = moving {
            window.request_animation_frame();
            Some(at)
        } else {
            self.slide = None;
            None
        }
    }

    fn choices(&self, thumb: bool, focused: bool, cx: &mut Context<Self>) -> Div {
        let p = self.palette;
        let laid_out = self.laid_out.clone();
        let row = div().flex().on_children_prepainted(move |bounds, _, _| {
            *laid_out.borrow_mut() = spans(&bounds);
        });
        self.choices
            .iter()
            .enumerate()
            .fold(row, |row, (i, label)| {
                let picked = i == self.picked;
                let base = choice(p, i, label.clone(), false, picked)
                    .id(("choice", i))
                    .role(Role::Tab)
                    .aria_selected(picked);
                row.child(if picked {
                    base.track_focus(&self.focus)
                        .when(!thumb, |b| raise(b, p, focused))
                } else {
                    base.cursor_pointer()
                        .hover(move |s| s.text_color(rgb(p.text)))
                        .active(move |s| s.bg(rgb(p.active)).text_color(rgb(p.text)))
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            this.pick(i, window, cx);
                        }))
                })
            })
    }
}

impl EventEmitter<Picked> for Segmented {}

impl Render for Segmented {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;
        let focused = self.focus.is_focused(window) && window.last_input_was_keyboard();
        let thumb = self.sliding(window).map(|at| {
            raise(
                div()
                    .absolute()
                    .top(px(PAD))
                    .left(px(PAD + at.x))
                    .w(px(at.w))
                    .h(px(tokens::height::SEGMENT))
                    .rounded(px(tokens::radius::SMALL)),
                p,
                focused,
            )
        });
        let row = self.choices(thumb.is_some(), focused, cx);
        track(p, self.id.clone())
            .aria_label(self.label.clone())
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                let keys = &event.keystroke;
                if keys.modifiers.modified() {
                    return;
                }
                let next =
                    dir_of(&keys.key).and_then(|dir| step(this.picked, this.choices.len(), dir));
                if let Some(next) = next {
                    this.pick(next, window, cx);
                    cx.stop_propagation();
                }
            }))
            .children(thumb)
            .child(row)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{point, size};

    fn span(x: f32, w: f32) -> Span {
        Span { x, w }
    }

    fn close(a: Span, b: Span) -> bool {
        (a.x - b.x).abs() < 1e-4 && (a.w - b.w).abs() < 1e-4
    }

    #[test]
    fn the_arrow_keys_move_the_pick_and_nothing_else_does() {
        assert_eq!(dir_of("left"), Some(Dir::Back));
        assert_eq!(dir_of("right"), Some(Dir::On));
        assert_eq!(dir_of("up"), None);
        assert_eq!(dir_of("enter"), None);
    }

    #[test]
    fn a_step_moves_one_choice_and_wraps_at_both_ends() {
        assert_eq!(step(0, 3, Dir::On), Some(1));
        assert_eq!(step(1, 3, Dir::Back), Some(0));
        assert_eq!(step(2, 3, Dir::On), Some(0));
        assert_eq!(step(0, 3, Dir::Back), Some(2));
    }

    #[test]
    fn a_step_with_nothing_to_pick_picks_nothing_and_one_choice_stays_put() {
        assert_eq!(step(0, 0, Dir::On), None);
        assert_eq!(step(0, 1, Dir::On), Some(0));
        assert_eq!(step(0, 1, Dir::Back), Some(0));
    }

    #[test]
    fn a_first_pick_past_the_end_starts_on_the_last_choice() {
        assert_eq!(first_pick(1, 3), 1);
        assert_eq!(first_pick(9, 3), 2);
        assert_eq!(first_pick(4, 0), 0);
    }

    #[test]
    fn a_pick_past_the_end_steps_from_the_last_choice() {
        assert_eq!(step(7, 3, Dir::Back), Some(1));
        assert_eq!(step(7, 3, Dir::On), Some(0));
    }

    #[test]
    fn spans_are_measured_from_the_first_choice() {
        let bounds = [
            Bounds::new(point(px(102.0), px(2.0)), size(px(70.0), px(24.0))),
            Bounds::new(point(px(172.0), px(2.0)), size(px(64.0), px(24.0))),
        ];
        assert_eq!(spans(&bounds), vec![span(0.0, 70.0), span(70.0, 64.0)]);
        assert_eq!(spans(&[]), Vec::new());
    }

    #[test]
    fn a_span_moves_toward_another_and_its_width_never_goes_negative() {
        let (a, b) = (span(0.0, 70.0), span(70.0, 64.0));
        assert!(close(a.toward(b, 0.0), a));
        assert!(close(a.toward(b, 1.0), b));
        assert!(close(a.toward(b, 0.5), span(35.0, 67.0)));
        assert!(close(
            span(0.0, 10.0).toward(span(0.0, 50.0), -1.0),
            span(0.0, 0.0)
        ));
    }

    #[test]
    fn a_slide_ends_on_its_target_when_its_time_is_up() {
        let (a, b) = (span(0.0, 70.0), span(70.0, 64.0));
        let done = Duration::from_millis(motion::THUMB.ms);
        assert_eq!(thumb_at(a, b, done), (b, false));
        assert_eq!(thumb_at(a, b, done * 3), (b, false));
        let (start, moving) = thumb_at(a, b, Duration::ZERO);
        assert!(moving);
        assert!(close(start, a));
    }

    #[test]
    fn the_thumb_overshoots_its_target_before_it_settles() {
        let (a, b) = (span(0.0, 70.0), span(70.0, 64.0));
        // Sampled every 10 ms across the slide and a little past its end.
        let past = (1..28)
            .map(|tick| thumb_at(a, b, Duration::from_millis(tick * 10)).0.x)
            .fold(f32::MIN, f32::max);
        assert!(past > b.x, "the farthest point was {past}");
    }

    #[test]
    fn a_new_slide_sets_off_from_where_the_thumb_is_now() {
        let (a, b) = (span(0.0, 70.0), span(70.0, 64.0));
        let now = Instant::now();
        assert_eq!(set_off(None, b, now), b);
        let started = now.checked_sub(Duration::from_millis(100)).unwrap_or(now);
        let mid = set_off(Some(Slide { from: a, started }), b, now);
        let elapsed = now.saturating_duration_since(started);
        assert!(close(mid, thumb_at(a, b, elapsed).0));
        let later = now + Duration::from_secs(1);
        let settled = set_off(
            Some(Slide {
                from: a,
                started: now,
            }),
            b,
            later,
        );
        assert!(close(settled, b));
    }

    #[test]
    fn the_track_pads_a_choice_to_the_control_height() {
        assert!((PAD - 2.0).abs() < f32::EPSILON);
    }
}
