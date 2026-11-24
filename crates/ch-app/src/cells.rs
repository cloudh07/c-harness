//! The nine-cell mark, drawn: a 3 by 3 grid of small squares whose lit cells name a state.
//!
//! The states, the sizes and the Working orbit are numbers in [`ch_ui::cells`]; this file draws
//! them. Working goes round on the clock the app's animations share. When the system asks for
//! less motion it rests as the board's still comet, not as its first moving frame, so the caller
//! passes [`gpui_kit::App::reduce_motion`] in.
//!
//! The mark is for a state and for the agent's own work. Ordinary loading takes the ring.

use std::time::Duration;

use ch_ui::Palette;
use ch_ui::cells::{Frame, OFF_ALPHA, ORBIT_MS, Size, State};
use ch_ui::ring::center_drop;
use gpui_kit::{
    Animation, AnimationExt, AnyElement, Bounds, ElementId, Hsla, IntoElement, ParentElement,
    Pixels, Styled, Window, canvas, div, fill, point, px, rgb,
};

/// The mark for `state` in `size`, centred in a slot `slot` px wide, so it can stand where an
/// icon of that width stands. Working goes round unless `reduce_motion` is set.
pub fn mark(
    id: impl Into<ElementId>,
    p: &Palette,
    state: State,
    size: Size,
    slot: f32,
    reduce_motion: bool,
) -> AnyElement {
    let colors = Colors {
        lit: state.color(p),
        off: p.text,
    };
    let slot = div().flex_none().w(px(slot)).min_h(px(slot));
    if state.moves() && !reduce_motion {
        slot.with_animation(id, orbit(), move |slot, phase| {
            slot.child(grid(colors, size, state.frame(phase)))
        })
        .into_any_element()
    } else {
        slot.child(grid(colors, size, state.still()))
            .into_any_element()
    }
}

/// One trip round the outer cells, repeated on the shared clock. Like the ring, it has no frame
/// cap: a cap on Windows drew uneven frames that read as stutter.
fn orbit() -> Animation {
    Animation::new(Duration::from_millis(ORBIT_MS)).repeat_synced()
}

#[derive(Clone, Copy)]
struct Colors {
    lit: u32,
    /// Unlit cells are this color at [`OFF_ALPHA`].
    off: u32,
}

/// The nine cells as `frame` lights them, filling the slot they are put in.
fn grid(colors: Colors, size: Size, frame: Frame) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| paint(bounds, colors, size, frame, window),
    )
    .absolute()
    .size_full()
}

fn paint(bounds: Bounds<Pixels>, colors: Colors, size: Size, frame: Frame, window: &mut Window) {
    // Whole device pixels for the cells and the gaps, so every cell is the same
    // size and its edges are sharp at any scale.
    let scale = window.scale_factor();
    let device = |v: f32| (v * scale).round() / scale;
    let whole = |v: f32| (v * scale).round().max(1.0) / scale;
    let (cell, gap) = (whole(size.cell), whole(size.gap));
    let span = 3.0 * cell + 2.0 * gap;
    let width = f32::from(bounds.size.width);
    let line = f32::from(window.line_height());
    let drop = center_drop(span, f32::from(bounds.size.height), line);
    let left = device(f32::from(bounds.origin.x) + (width - span) / 2.0);
    let top = device(f32::from(bounds.origin.y) + drop - span / 2.0);

    let lit: Hsla = rgb(colors.lit).into();
    let off = Hsla {
        a: OFF_ALPHA,
        ..rgb(colors.off).into()
    };
    let radius = px(size.radius());
    for (index, shown) in (0u8..).zip(frame) {
        let x = left + f32::from(index % 3) * (cell + gap);
        let y = top + f32::from(index / 3) * (cell + gap);
        let color = shown.map_or(off, |alpha| Hsla { a: alpha, ..lit });
        let corners = (point(px(x), px(y)), point(px(x + cell), px(y + cell)));
        window.paint_quad(
            fill(Bounds::from_corners(corners.0, corners.1), color).corner_radii(radius),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::orbit;
    use ch_ui::cells::ORBIT_MS;
    use std::time::Duration;

    #[test]
    fn the_orbit_goes_round_on_the_displays_frames_and_never_ends() {
        let orbit = orbit();

        assert_eq!(orbit.duration, Duration::from_millis(ORBIT_MS));
        assert!(
            ((orbit.easing)(0.3) - 0.3).abs() < 1e-6,
            "the head keeps an even pace"
        );
        assert!(orbit.max_fps.is_none());
        assert!(orbit.synced);
        assert!(!orbit.oneshot);
    }
}
