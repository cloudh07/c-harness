//! The loading ring: a faint circle with one arc that turns while work is in flight.
//!
//! The sizes and the motion are numbers in [`ch_ui::ring`]; this file draws them. Every ring
//! follows one clock shared by the app, so rings on screen together turn together. When the
//! system asks for less motion the ring holds its first frame: GPUI draws a repeating animation
//! once at phase zero and schedules no more frames.
//!
//! A ring never stands alone. A word beside it, or the name of the control it sits in, says what
//! is in flight, and the ring takes that text's color. It is on screen only while the work runs:
//! the outcome takes its place.

use std::time::Duration;

use ch_ui::ring::{Arc, CYCLE_MS, STROKE, TRACK_ALPHA, arc, center_drop, unit_point};
use ch_ui::{Palette, Status};
use gpui_kit::{
    Animation, AnimationExt, AnyElement, Bounds, Div, ElementId, Hsla, IntoElement, ParentElement,
    Path, PathBuilder, Pixels, SharedString, Styled, Window, canvas, div, point, px, rgb,
};

use crate::assets::status_glyph;

/// A ring that turns for as long as it is on screen, or holds its first frame when motion is
/// reduced (GPUI does that for every `with_animation`). `size` is one of the sizes in
/// [`ch_ui::ring`] and `color` is the color of the text beside it.
///
/// In a row that centers its items the ring sits in the middle. In a row whose text may wrap,
/// leave the items stretched and the ring stays level with the first line.
pub fn ring(id: impl Into<ElementId>, size: f32, color: u32) -> impl IntoElement {
    slot(size).with_animation(id, turn(), move |slot, phase| {
        slot.child(frame(color, arc(phase)))
    })
}

/// One cycle, repeated on the clock every ring shares.
///
/// No frame cap. GPUI's cap waits on a timer after each draw and then for the display's next
/// frame, so a cap of 30 drew about 19 uneven frames a second on Windows and read as stutter.
/// Without one the ring is redrawn on each of the display's frames.
pub(crate) fn turn() -> Animation {
    Animation::new(Duration::from_millis(CYCLE_MS)).repeat_synced()
}

/// The ring as it stands when motion is reduced.
pub fn still(size: f32, color: u32) -> Div {
    slot(size).child(frame(color, arc(0.0)))
}

/// A ring that turns, or holds its first frame when the system asks for less motion.
pub fn turning(id: impl Into<ElementId>, size: f32, color: u32, reduce_motion: bool) -> AnyElement {
    if reduce_motion {
        still(size, color).into_any_element()
    } else {
        ring(id, size, color).into_any_element()
    }
}

/// The glyph for `status`, or the ring while that status is running.
pub fn status_or_ring(
    p: Palette,
    id: impl Into<ElementId>,
    status: Status,
    size: f32,
    color: u32,
) -> AnyElement {
    if status == Status::Running {
        ring(id, size, color).into_any_element()
    } else {
        status_glyph(p, status, px(size)).into_any_element()
    }
}

/// A muted line that names work in flight, with the ring before it. The caller sets the text
/// size, and `size` is the ring that goes with it.
pub fn in_flight(p: Palette, size: f32, text: impl Into<SharedString>) -> Div {
    let text = text.into();
    div()
        .flex()
        .gap_2()
        .text_color(rgb(p.text_muted))
        .child(ring(text.clone(), size, p.text_muted))
        .child(div().flex_1().min_w_0().child(text))
}

/// The box a ring is drawn in: as wide as the ring, and at least as tall.
pub(crate) fn slot(size: f32) -> Div {
    div().flex_none().w(px(size)).min_h(px(size))
}

/// The track and `moving`, the arc on it, filling the slot they are put in.
pub(crate) fn frame(color: u32, moving: Arc) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| paint(bounds, color, moving, window),
    )
    .absolute()
    .size_full()
}

fn paint(bounds: Bounds<Pixels>, color: u32, moving: Arc, window: &mut Window) {
    let full: Hsla = rgb(color).into();
    let track = Hsla {
        a: TRACK_ALPHA,
        ..full
    };
    let line = f32::from(window.line_height());
    for (arc, color) in [(Arc::FULL, track), (moving, full)] {
        // A stroke that cannot be built is left out of this frame. The text beside the ring
        // still says what is in flight.
        if let Some(path) = stroke(bounds, arc, line) {
            window.paint_path(path, color);
        }
    }
}

fn stroke(bounds: Bounds<Pixels>, arc: Arc, line: f32) -> Option<Path<Pixels>> {
    let size = f32::from(bounds.size.width);
    let drop = center_drop(size, f32::from(bounds.size.height), line);
    let mid_x = f32::from(bounds.origin.x) + size / 2.0;
    let mid_y = f32::from(bounds.origin.y) + drop;
    let radius = (size - STROKE) / 2.0;
    let at = |turn: f32| {
        let (x, y) = unit_point(turn);
        point(px(mid_x + radius * x), px(mid_y + radius * y))
    };
    let mut stops = arc.stops();
    let mut path = PathBuilder::stroke(px(STROKE));
    path.move_to(at(stops.next()?));
    for turn in stops {
        path.arc_to(
            point(px(radius), px(radius)),
            px(0.0),
            false,
            true,
            at(turn),
        );
    }
    if arc.sweep >= 1.0 {
        // The track's two ends meet, and closing it joins them without a seam.
        path.close();
    }
    path.build().ok()
}

#[cfg(test)]
mod tests {
    use super::turn;

    #[test]
    fn the_ring_turns_on_the_displays_frames_and_never_ends() {
        let turn = turn();

        assert!(turn.max_fps.is_none());
        assert!(turn.synced);
        assert!(!turn.oneshot);
    }
}
