//! The nine-cell mark, drawn: a 3 by 3 grid of small squares whose lit cells name a state, and
//! the rows of the same cells that draw the context meter, a risk level and a trace's steps.
//!
//! The states, the sizes and the motion are numbers in [`ch_ui::cells`] and
//! [`ch_ui::cell_row`]; this file draws them. Working, Waiting and Writing move on the clock the
//! app's animations share, and so does the cell that marks a running step. When the system asks
//! for less motion each rests as the board's still frame, not as its first moving one, so the
//! caller passes [`gpui_kit::App::reduce_motion`] in.
//!
//! A mark handed a new state changes to it cell by cell, as [`ch_ui::morph`] times it, starting
//! from the cells as they were last painted, so a change that comes in the middle of another, or
//! of a motion, starts from what was on screen. With less motion asked for, the change is
//! instant.
//!
//! The mark is for a state and for the agent's own work. Ordinary loading takes the ring.

use std::cell::Cell as Shared;
use std::rc::Rc;
use std::time::{Duration, Instant};

use ch_ui::Palette;
use ch_ui::cell_row::{self, BLINK_MS, Cell, Row};
use ch_ui::cells::{Frame, OFF_ALPHA, Size, State};
use ch_ui::morph::{self, Ink, Inks};
use ch_ui::ring::center_drop;
use ch_ui::thread::tape::{self, Stretch};
use gpui_kit::{
    Animation, AnimationExt, AnyElement, App, Bounds, ElementId, Hsla, IntoElement, ParentElement,
    Pixels, RenderOnce, Rgba, Styled, Window, canvas, div, fill, point, px, rgb,
};

/// The mark for `state` in `size`, centred in a slot `slot` px wide, so it can stand where an
/// icon of that width stands. A state that moves does so unless `reduce_motion` is set, and a
/// new state comes in cell by cell unless it is set.
pub fn mark(
    id: impl Into<ElementId>,
    p: &Palette,
    state: State,
    size: Size,
    slot: f32,
    reduce_motion: bool,
) -> AnyElement {
    Mark {
        id: id.into(),
        palette: *p,
        state,
        size,
        slot,
        reduce_motion,
    }
    .into_any_element()
}

#[derive(IntoElement)]
struct Mark {
    id: ElementId,
    palette: Palette,
    state: State,
    size: Size,
    slot: f32,
    reduce_motion: bool,
}

impl RenderOnce for Mark {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            id,
            palette,
            state,
            size,
            slot,
            reduce_motion,
        } = self;
        let memory = window.use_keyed_state(id.clone(), cx, |_, _| Memory::new(state));
        let (change, painted) = memory.update(cx, |memory, _| {
            let change = memory.show(state, Instant::now(), reduce_motion);
            (change, Rc::clone(&memory.painted))
        });
        let slot = div().flex_none().w(px(slot)).min_h(px(slot));
        match state.cycle_ms() {
            Some(ms) if !reduce_motion => slot
                .with_animation(id, looping(ms), move |slot, phase| {
                    let inks = showing(state, &palette, &state.frame(phase), change);
                    slot.child(grid(Rc::clone(&painted), size, inks))
                })
                .into_any_element(),
            _ => {
                if change.is_some() {
                    // A still mark has no animation of its own to bring the change's next frame.
                    window.request_animation_frame();
                }
                let inks = showing(state, &palette, &state.still(), change);
                slot.child(grid(painted, size, inks)).into_any_element()
            }
        }
    }
}

/// What a mark keeps from one frame to the next: the state it last showed, the change to that
/// state if one is under way, and the cells as they were last painted.
struct Memory {
    state: State,
    change: Option<Change>,
    /// Written each time the mark is painted, so a change starts from what was on screen.
    painted: Rc<Shared<Option<Inks>>>,
}

/// A change under way: the cells it started from and when.
#[derive(Clone, Copy)]
struct Change {
    from: Inks,
    started: Instant,
}

impl Memory {
    fn new(state: State) -> Self {
        Self {
            state,
            change: None,
            painted: Rc::new(Shared::new(None)),
        }
    }

    /// Shows `state` at `now`, and gives the change in progress as the cells it started from and
    /// how long it has run. A state other than the last one starts a change from the cells as
    /// last painted; with nothing painted yet, or less motion asked for, it is simply shown. A
    /// change that has run its course is over.
    fn show(
        &mut self,
        state: State,
        now: Instant,
        reduce_motion: bool,
    ) -> Option<(Inks, Duration)> {
        if state != self.state {
            self.state = state;
            self.change = self.painted.get().map(|from| Change { from, started: now });
        }
        if reduce_motion {
            self.change = None;
        }
        let change = self.change?;
        let elapsed = now.saturating_duration_since(change.started);
        if morph::over(elapsed) {
            self.change = None;
            return None;
        }
        Some((change.from, elapsed))
    }
}

/// The cells to paint for `frame` of `state`, part way through `change` if one is under way.
fn showing(state: State, p: &Palette, frame: &Frame, change: Option<(Inks, Duration)>) -> Inks {
    let to = morph::inks(state, p, frame);
    change.map_or(to, |(from, elapsed)| {
        morph::morph(&from, &to, state.moving_cells(), elapsed)
    })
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

/// One row's stretch of the tape under a trace's mark, filling the slot it is put in: the slot
/// is the tape's column, as tall as its row, so a step's first cell can carry on from the row
/// above. A running step's lit cell blinks unless `reduce_motion` is set.
pub fn tape(
    id: impl Into<ElementId>,
    p: &Palette,
    stretch: Stretch,
    reduce_motion: bool,
) -> AnyElement {
    let layer = div().absolute().size_full();
    let p = *p;
    if stretch.blinks() && !reduce_motion {
        layer
            .with_animation(id, looping(BLINK_MS), move |layer, phase| {
                layer.child(tape_cells(stretch, p, cell_row::blink(phase)))
            })
            .into_any_element()
    } else {
        layer.child(tape_cells(stretch, p, 1.0)).into_any_element()
    }
}

/// The color each of a stretch's `count` cells shows, with a running step's lit cell at `live`
/// alpha.
fn tape_shades(stretch: Stretch, p: &Palette, live: f32, count: usize) -> Vec<Hsla> {
    let lit = stretch.lit();
    (0..count)
        .map(|index| match lit {
            Some((at, tone)) if at == index => Hsla {
                a: if tone.blinks() { live } else { 1.0 },
                ..rgb(tone.lit(p)).into()
            },
            _ => unlit(p.text),
        })
        .collect()
}

fn tape_cells(stretch: Stretch, p: Palette, live: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| paint_tape(bounds, stretch, &p, live, window),
    )
    .absolute()
    .size_full()
}

fn paint_tape(
    bounds: Bounds<Pixels>,
    stretch: Stretch,
    p: &Palette,
    live: f32,
    window: &mut Window,
) {
    let scale = window.scale_factor();
    let side = whole(tape::CELL, scale);
    let x = device(f32::from(bounds.origin.x) + tape::CELL_LEFT, scale);
    let origin = f32::from(bounds.origin.y);
    let tops = stretch.tops(f32::from(bounds.size.height));
    let shades = tape_shades(stretch, p, live, tops.len());
    for (top, color) in tops.into_iter().zip(shades) {
        let y = device(origin + top, scale);
        square(window, x, y, side, tape::RADIUS, color);
    }
}

/// One cycle of a moving pattern, repeated on the shared clock. Like the ring, it has no frame
/// cap: a cap on Windows drew uneven frames that read as stutter.
fn looping(ms: u64) -> Animation {
    Animation::new(Duration::from_millis(ms)).repeat_synced()
}

/// The color unlit cells show: the text color at [`OFF_ALPHA`], the board's `--cell-off`.
fn unlit(text: u32) -> Hsla {
    Hsla {
        a: OFF_ALPHA,
        ..rgb(text).into()
    }
}

/// A cell's ink as gpui paints it, its opacity folded into the alpha.
fn hsla(ink: Ink) -> Hsla {
    let color = ink.color;
    Rgba {
        r: color.r,
        g: color.g,
        b: color.b,
        a: ink.alpha(),
    }
    .into()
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

/// The nine cells in `inks`, filling the slot they are put in. Painting them writes them to
/// `painted`, for the next change to start from.
fn grid(painted: Rc<Shared<Option<Inks>>>, size: Size, inks: Inks) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            paint_grid(bounds, size, &inks, window);
            painted.set(Some(inks));
        },
    )
    .absolute()
    .size_full()
}

fn paint_grid(bounds: Bounds<Pixels>, size: Size, inks: &Inks, window: &mut Window) {
    let scale = window.scale_factor();
    let (cell, gap) = (whole(size.cell, scale), whole(size.gap, scale));
    let span = 3.0 * cell + 2.0 * gap;
    let width = f32::from(bounds.size.width);
    let line = f32::from(window.line_height());
    let drop = center_drop(span, f32::from(bounds.size.height), line);
    let left = device(f32::from(bounds.origin.x) + (width - span) / 2.0, scale);
    let top = device(f32::from(bounds.origin.y) + drop - span / 2.0, scale);

    for (index, &ink) in (0u8..).zip(inks) {
        let x = left + f32::from(index % 3) * (cell + gap);
        let y = top + f32::from(index / 3) * (cell + gap);
        square(window, x, y, cell, size.radius(), hsla(ink));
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
    use super::{Memory, hsla, looping, shades, showing, tape_shades, unlit};
    use ch_ui::cell_row::{Risk, Step, meter, strip};
    use ch_ui::cells::{OFF_ALPHA, State};
    use ch_ui::morph::{self, Ink, Inks};
    use ch_ui::thread::tape::{LIT, Stretch, Tone};
    use ch_ui::{DARK, LIGHT};
    use gpui_kit::{Hsla, rgb};
    use std::time::{Duration, Instant};

    fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    fn still(state: State) -> Inks {
        morph::inks(state, &LIGHT, &state.still())
    }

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
    fn a_still_mark_paints_the_colors_it_painted_before_it_could_change() {
        for p in [LIGHT, DARK] {
            for state in State::ALL {
                let lit: Hsla = rgb(state.color(&p)).into();
                let inks = morph::inks(state, &p, &state.still());
                for (ink, shown) in inks.into_iter().zip(state.still()) {
                    let expected = shown.map_or(unlit(p.text), |a| Hsla { a, ..lit });
                    let painted = hsla(ink);
                    assert!(
                        (painted.h - expected.h).abs() < 1e-4
                            && (painted.s - expected.s).abs() < 1e-4
                            && (painted.l - expected.l).abs() < 1e-4
                            && (painted.a - expected.a).abs() < 1e-4,
                        "{state:?}: {painted:?} against {expected:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_mark_shows_its_first_state_at_once() {
        let mut memory = Memory::new(State::Idle);
        let now = Instant::now();
        assert_eq!(memory.show(State::Idle, now, false), None);
        assert_eq!(
            memory.show(State::NeedsYou, now, false),
            None,
            "nothing was painted, so there is nothing to change from"
        );
    }

    #[test]
    fn a_new_state_comes_in_from_the_cells_last_painted_and_is_over_at_230_ms() {
        let mut memory = Memory::new(State::Idle);
        memory.painted.set(Some(still(State::Idle)));
        let start = Instant::now();

        let begun = memory.show(State::NeedsYou, start, false);
        assert_eq!(begun, Some((still(State::Idle), ms(0))));
        let midway = memory.show(State::NeedsYou, start + ms(100), false);
        assert_eq!(midway, Some((still(State::Idle), ms(100))));
        assert_eq!(memory.show(State::NeedsYou, start + ms(230), false), None);
        assert_eq!(
            memory.show(State::NeedsYou, start + ms(100), false),
            None,
            "an ended change does not come back"
        );
    }

    #[test]
    fn a_change_that_comes_mid_change_starts_from_what_was_on_screen() {
        let mut memory = Memory::new(State::Idle);
        memory.painted.set(Some(still(State::Idle)));
        let start = Instant::now();
        let (from, _) = memory
            .show(State::NeedsYou, start, false)
            .expect("a change");
        let midway = morph::morph(
            &from,
            &still(State::NeedsYou),
            State::NeedsYou.moving_cells(),
            ms(90),
        );
        memory.painted.set(Some(midway));

        let retarget = memory.show(State::Failed, start + ms(90), false);
        assert_eq!(retarget, Some((midway, ms(0))));
    }

    #[test]
    fn with_less_motion_a_new_state_is_simply_shown() {
        let mut memory = Memory::new(State::Idle);
        memory.painted.set(Some(still(State::Idle)));
        let start = Instant::now();
        assert_eq!(memory.show(State::Landed, start, true), None);

        assert!(memory.show(State::Failed, start, false).is_some());
        assert_eq!(
            memory.show(State::Failed, start + ms(20), true),
            None,
            "a change under way stops when less motion is asked for"
        );
    }

    #[test]
    fn the_cells_painted_follow_the_change() {
        let (from, to) = (still(State::Idle), still(State::Review));
        let frame = State::Review.still();
        assert_eq!(showing(State::Review, &LIGHT, &frame, None), to);
        assert_eq!(
            showing(State::Review, &LIGHT, &frame, Some((from, ms(0)))),
            from
        );
        let end = showing(State::Review, &LIGHT, &frame, Some((from, ms(230))));
        assert!(
            end.iter().zip(&to).all(|(a, b)| painted_alike(*a, *b)),
            "the mixed colors land on the new state's to within rounding"
        );
    }

    fn painted_alike(a: Ink, b: Ink) -> bool {
        let (x, y) = (hsla(a), hsla(b));
        (x.h - y.h).abs() < 1e-4
            && (x.s - y.s).abs() < 1e-4
            && (x.l - y.l).abs() < 1e-4
            && (x.a - y.a).abs() < 1e-4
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

    #[test]
    fn a_tape_lights_one_cell_in_its_steps_tone_and_only_a_running_one_blinks() {
        let lit = usize::from(LIT);
        for p in [LIGHT, DARK] {
            for tone in [Tone::Muted, Tone::Live, Tone::Hot, Tone::Bad] {
                let step = Stretch::Step { tone, last: false };
                let shown = tape_shades(step, &p, 0.25, 4);
                let color: Hsla = rgb(tone.lit(&p)).into();
                let alpha = if tone == Tone::Live { 0.25 } else { 1.0 };
                assert_eq!(shown[lit], Hsla { a: alpha, ..color }, "{tone:?}");
                for (index, &cell) in shown.iter().enumerate() {
                    if index != lit {
                        assert_eq!(cell, unlit(p.text), "{tone:?} cell {index}");
                    }
                }
            }
            for stretch in [Stretch::Thought, Stretch::Link] {
                let shown = tape_shades(stretch, &p, 0.25, 7);
                assert!(shown.iter().all(|&c| c == unlit(p.text)), "{stretch:?}");
            }
        }
    }
}
