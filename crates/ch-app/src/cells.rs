//! The nine-cell mark, drawn: a 3 by 3 grid of small squares whose lit cells name a state, and
//! the rows of the same cells that draw the context meter, a risk level and a trace's steps.
//!
//! The states, the sizes and the motion are numbers in [`ch_ui::cells`] and
//! [`ch_ui::cell_row`]; this file draws them. Working, Waiting and Writing move on the clock the
//! app's animations share, and so does the cell that marks a running step. When the system asks
//! for less motion each rests as the board's still frame, not as its first moving one, so the
//! caller passes [`gpui_kit::App::reduce_motion`] in.
//!
//! The mark is for a state and for the agent's own work. Ordinary loading takes the ring.

use std::time::Duration;

use ch_ui::Palette;
use ch_ui::cell_row::{self, BLINK_MS, Cell, Row};
use ch_ui::cells::{Frame, OFF_ALPHA, Size, State};
use ch_ui::ring::center_drop;
use gpui_kit::{
    Animation, AnimationExt, AnyElement, Bounds, ElementId, Hsla, IntoElement, ParentElement,
    Pixels, Styled, Window, canvas, div, fill, point, px, rgb,
};

/// The mark for `state` in `size`, centred in a slot `slot` px wide, so it can stand where an
/// icon of that width stands. A state that moves does so unless `reduce_motion` is set.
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
    match state.cycle_ms() {
        Some(ms) if !reduce_motion => slot
            .with_animation(id, looping(ms), move |slot, phase| {
                slot.child(grid(colors, size, state.frame(phase)))
            })
            .into_any_element(),
        _ => slot
            .child(grid(colors, size, state.still()))
            .into_any_element(),
    }
}

/// A row of cells as wide as its cells and one cell high, for a line of text to centre it in.
/// A running step's cell blinks unless `reduce_motion` is set; held still it is fully lit.
pub fn cells(id: impl Into<ElementId>, p: &Palette, row: &Row, reduce_motion: bool) -> AnyElement {
    let slot = div()
        .flex_none()
        .relative()
        .w(px(row.width()))
        .h(px(cell_row::CELL));
    if row.moves() && !reduce_motion {
        let (row, p) = (row.clone(), *p);
        slot.with_animation(id, looping(BLINK_MS), move |slot, phase| {
            slot.child(line(shades(&row, &p, cell_row::blink(phase))))
        })
        .into_any_element()
    } else {
        slot.child(line(shades(row, p, 1.0))).into_any_element()
    }
}

/// One cycle of a moving pattern, repeated on the shared clock. Like the ring, it has no frame
/// cap: a cap on Windows drew uneven frames that read as stutter.
fn looping(ms: u64) -> Animation {
    Animation::new(Duration::from_millis(ms)).repeat_synced()
}

#[derive(Clone, Copy)]
struct Colors {
    lit: u32,
    /// Unlit cells are this color at [`OFF_ALPHA`].
    off: u32,
}

/// The color unlit cells show: the text color at [`OFF_ALPHA`], the board's `--cell-off`.
fn unlit(text: u32) -> Hsla {
    Hsla {
        a: OFF_ALPHA,
        ..rgb(text).into()
    }
}

/// The color each cell of `row` shows, with a running step's cell at `live` alpha.
fn shades(row: &Row, p: &Palette, live: f32) -> Vec<Hsla> {
    row.cells
        .iter()
        .map(|&cell| match row.color(cell, p) {
            None => unlit(p.text),
            Some(color) if cell == Cell::Live => Hsla {
                a: live,
                ..rgb(color).into()
            },
            Some(color) => rgb(color).into(),
        })
        .collect()
}

/// Whole device pixels for a length, never less than one, so every cell is the same size and its
/// edges are sharp at any scale.
fn whole(v: f32, scale: f32) -> f32 {
    (v * scale).round().max(1.0) / scale
}

/// A position snapped to the nearest device pixel.
fn device(v: f32, scale: f32) -> f32 {
    (v * scale).round() / scale
}

fn square(window: &mut Window, x: f32, y: f32, side: f32, radius: f32, color: Hsla) {
    let corners = (point(px(x), px(y)), point(px(x + side), px(y + side)));
    window.paint_quad(
        fill(Bounds::from_corners(corners.0, corners.1), color).corner_radii(px(radius)),
    );
}

/// The nine cells as `frame` lights them, filling the slot they are put in.
fn grid(colors: Colors, size: Size, frame: Frame) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| paint_grid(bounds, colors, size, frame, window),
    )
    .absolute()
    .size_full()
}

fn paint_grid(
    bounds: Bounds<Pixels>,
    colors: Colors,
    size: Size,
    frame: Frame,
    window: &mut Window,
) {
    let scale = window.scale_factor();
    let (cell, gap) = (whole(size.cell, scale), whole(size.gap, scale));
    let span = 3.0 * cell + 2.0 * gap;
    let width = f32::from(bounds.size.width);
    let line = f32::from(window.line_height());
    let drop = center_drop(span, f32::from(bounds.size.height), line);
    let left = device(f32::from(bounds.origin.x) + (width - span) / 2.0, scale);
    let top = device(f32::from(bounds.origin.y) + drop - span / 2.0, scale);

    let lit: Hsla = rgb(colors.lit).into();
    let off = unlit(colors.off);
    for (index, shown) in (0u8..).zip(frame) {
        let x = left + f32::from(index % 3) * (cell + gap);
        let y = top + f32::from(index / 3) * (cell + gap);
        let color = shown.map_or(off, |alpha| Hsla { a: alpha, ..lit });
        square(window, x, y, cell, size.radius(), color);
    }
}

/// The cells side by side in `shades`, filling the slot they are put in.
fn line(shades: Vec<Hsla>) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| paint_line(bounds, &shades, window),
    )
    .absolute()
    .size_full()
}

fn paint_line(bounds: Bounds<Pixels>, shades: &[Hsla], window: &mut Window) {
    let scale = window.scale_factor();
    let (cell, gap) = (whole(cell_row::CELL, scale), whole(cell_row::GAP, scale));
    let left = device(f32::from(bounds.origin.x), scale);
    let middle = f32::from(bounds.origin.y) + f32::from(bounds.size.height) / 2.0;
    let top = device(middle - cell / 2.0, scale);
    let mut x = left;
    for &color in shades {
        square(window, x, top, cell, cell_row::RADIUS, color);
        x += cell + gap;
    }
}

#[cfg(test)]
mod tests {
    use super::{looping, shades, unlit};
    use ch_ui::cell_row::{Risk, Step, meter, strip};
    use ch_ui::cells::{OFF_ALPHA, State};
    use ch_ui::{DARK, LIGHT};
    use gpui_kit::{Hsla, rgb};
    use std::time::Duration;

    #[test]
    fn every_moving_state_loops_on_the_displays_frames_for_its_own_cycle() {
        for (state, ms) in [
            (State::Working, 1200),
            (State::Waiting, 1400),
            (State::Writing, 1600),
        ] {
            let cycle = looping(state.cycle_ms().expect("moves"));

            assert_eq!(cycle.duration, Duration::from_millis(ms), "{state:?}");
            assert!(
                ((cycle.easing)(0.3) - 0.3).abs() < 1e-6,
                "{state:?}: the clock keeps an even pace; the pattern eases itself"
            );
            assert!(cycle.max_fps.is_none(), "{state:?}");
            assert!(cycle.synced, "{state:?}");
            assert!(!cycle.oneshot, "{state:?}");
        }
    }

    #[test]
    fn unlit_cells_are_the_text_at_a_tenth() {
        for p in [LIGHT, DARK] {
            let text: Hsla = rgb(p.text).into();
            let off = unlit(p.text);
            assert!((off.a - OFF_ALPHA).abs() < 1e-6);
            assert!((off.h - text.h).abs() < 1e-6 && (off.l - text.l).abs() < 1e-6);
        }
    }

    #[test]
    fn a_row_shades_its_cells_by_tone_and_only_the_live_one_takes_the_blink() {
        let p = LIGHT;
        let running = strip(&[Step::Done, Step::Failed, Step::Running]);
        let shown = shades(&running, &p, 0.25);
        let muted: Hsla = rgb(p.text_muted).into();
        let danger: Hsla = rgb(p.danger).into();
        let text: Hsla = rgb(p.text).into();
        assert_eq!(shown[0], muted);
        assert_eq!(shown[1], danger);
        assert_eq!(shown[2], Hsla { a: 0.25, ..text });

        let meter = shades(&meter(38), &p, 0.25);
        assert_eq!(meter.len(), 10);
        assert!(meter[..4].iter().all(|&c| c == text));
        assert!(meter[4..].iter().all(|&c| c == unlit(p.text)));

        let high = shades(&Risk::High.row(), &p, 0.25);
        assert!(high.iter().all(|&c| c == danger), "no live cell, no blink");
    }
}
