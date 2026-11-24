//! One ring drawn four ways, side by side, to find out why the ring reads as stutter.
//!
//! A test bench, not a design. Each row is one size and the numbers name the way:
//!
//! 1. The product ring: a stroke redrawn each frame, its length changing as it turns.
//! 2. The same stroke with its length held, turning at the tail's speed.
//! 3. The motion of 2, drawn as one picture that is turned.
//! 4. The stroke of 2, moved one fixed step each time the bench is drawn. It does not read the
//!    clock.
//!
//! If 2 looks smooth and 1 does not, the changing length is what reads as stutter. If 3 looks
//! smooth and 2 does not, it is the way a stroke is put on screen. If 4 looks smooth and 2 does
//! not, it is the clock: a ring that reads the time when it is laid out moves an uneven distance
//! between frames that are shown evenly. If none does, frames reach the screen unevenly or it is
//! this build. The largest row is no product size: a ring that stutters only when small points at
//! drawing, not at pacing.

use std::f32::consts::TAU;

use ch_ui::Palette;
use ch_ui::ring::{Arc, LG, PICTURE_MARGIN, SM, TRACK_ALPHA, arc, steady, svg as picture};
use gpui_kit::{
    AnimationExt, Div, Hsla, IntoElement, ParentElement, SharedString, Styled, Svg, Transformation,
    div, px, radians, rgb, svg,
};

use super::pair;
use super::trace::Recorder;
use crate::ring::{frame, slot, turn};

/// Four times the smallest ring. Not a size the product uses.
const LARGE: f32 = 48.0;
const LABEL_WIDTH: f32 = 40.0;
const LEGEND: &str = "1 stroke, length changes   2 stroke, one length   3 picture, one length   4 stroke, one step a draw";
/// How many draws take way 4 once around its cycle: the frames a 60 Hz display shows in one
/// cycle of the ring. The display is not asked for its rate, so way 4 turns faster or slower on
/// another one. It is a control to look at, not a way to draw the product ring.
const DRAWS_A_CYCLE: u16 = 144;

/// The four ways at three sizes. `trace` records the first ring of the first row, and `draws` is
/// how many times the bench has been drawn.
pub(super) fn rows(p: Palette, trace: Recorder, draws: u64) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(div().text_xs().text_color(rgb(p.text_muted)).child(LEGEND))
        .child(row(p, SM, p.text_muted, Some(trace), draws))
        .child(row(p, LG, p.text, None, draws))
        .child(row(p, LARGE, p.text, None, draws))
}

fn row(p: Palette, size: f32, color: u32, trace: Option<Recorder>, draws: u64) -> Div {
    let number = |text: &'static str| div().text_color(rgb(p.text_muted)).child(text);
    let size_label = div()
        .flex_none()
        .w(px(LABEL_WIDTH))
        .text_xs()
        .text_color(rgb(p.text_muted))
        .child(SharedString::from(format!("{size} px")));
    div()
        .flex()
        .items_center()
        .gap_6()
        .child(size_label)
        .child(pair(morphing(size, color, trace), number("1")))
        .child(pair(turning(size, color), number("2")))
        .child(pair(rotated(size, color), number("3")))
        .child(pair(stepping(size, color, draws), number("4")))
}

fn id(way: u8, size: f32) -> SharedString {
    format!("lab-{way}-{size}").into()
}

/// Way 1, the product ring.
fn morphing(size: f32, color: u32, trace: Option<Recorder>) -> impl IntoElement {
    slot(size).with_animation(id(1, size), turn(), move |slot, phase| {
        if let Some(trace) = &trace {
            trace.note(phase);
        }
        slot.child(frame(color, arc(phase)))
    })
}

/// Way 2, the product ring's stroke at one length.
fn turning(size: f32, color: u32) -> impl IntoElement {
    slot(size).with_animation(id(2, size), turn(), move |slot, phase| {
        slot.child(frame(color, steady(phase)))
    })
}

/// Way 3, the arc of way 2 as a picture that is turned about the ring's center.
fn rotated(size: f32, color: u32) -> impl IntoElement {
    let full: Hsla = rgb(color).into();
    let track = Hsla {
        a: TRACK_ALPHA,
        ..full
    };
    // The two pictures never change, so they are made once and only the turn is new per frame.
    let (circle, piece) = (picture(size, Arc::FULL), picture(size, steady(0.0)));
    slot(size).with_animation(id(3, size), turn(), move |slot, phase| {
        let angle = radians(TAU * steady(phase).start);
        slot.child(mask(size, &circle, track))
            .child(mask(size, &piece, full).with_transformation(Transformation::rotate(angle)))
    })
}

/// Way 4, the stroke of way 2 at the place the count of draws puts it.
///
/// It asks for no frame of its own. The other rings in the bench do, and it moves when they are
/// drawn.
fn stepping(size: f32, color: u32, draws: u64) -> impl IntoElement {
    slot(size).child(frame(color, steady(stepped(draws))))
}

/// How far around its cycle way 4 is after `draws` draws, from 0 up to 1.
fn stepped(draws: u64) -> f32 {
    let step = u16::try_from(draws % u64::from(DRAWS_A_CYCLE)).unwrap_or_default();
    f32::from(step) / f32::from(DRAWS_A_CYCLE)
}

/// `picture` in `color`, laid over a slot of `size` with its clear margin hanging outside.
fn mask(size: f32, picture: &str, color: Hsla) -> Svg {
    svg()
        .data(picture.as_bytes())
        .absolute()
        .top(px(-PICTURE_MARGIN))
        .left(px(-PICTURE_MARGIN))
        .size(px(size + 2.0 * PICTURE_MARGIN))
        .text_color(color)
}

#[cfg(test)]
mod tests {
    use ch_ui::ring::CYCLE_MS;

    use super::*;

    const CLOSE: f32 = 1e-6;

    #[test]
    fn way_four_moves_the_same_step_at_every_draw() {
        let one_step = 1.0 / f32::from(DRAWS_A_CYCLE);

        // Three times around, so the steps across the end of a cycle are in it.
        for draws in 0..u64::from(DRAWS_A_CYCLE) * 3 {
            let step = (stepped(draws + 1) - stepped(draws)).rem_euclid(1.0);

            assert!((step - one_step).abs() < CLOSE, "draw {draws}: {step}");
        }
    }

    #[test]
    fn way_four_is_back_at_the_start_after_one_cycle_of_draws() {
        let back = stepped(u64::from(DRAWS_A_CYCLE));

        assert!(back.abs() < CLOSE && stepped(0).abs() < CLOSE, "{back}");
    }

    #[test]
    fn way_four_takes_one_cycle_of_the_ring_at_sixty_draws_a_second() {
        const DRAWS_A_SECOND: u64 = 60;
        const MS_A_SECOND: u64 = 1000;

        assert_eq!(
            u64::from(DRAWS_A_CYCLE) * MS_A_SECOND,
            CYCLE_MS * DRAWS_A_SECOND
        );
    }
}
