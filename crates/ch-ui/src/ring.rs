//! The loading ring as plain numbers: its sizes, and where the arc is at each point of a cycle.
//!
//! A faint full circle, the track, carries one arc in the color of the text beside it. The arc's
//! tail turns at a constant speed while its length swells and shrinks once a cycle, so the head
//! always moves forward. Phase zero is the frame shown when motion is reduced.
//!
//! The ring takes the size of the slot it fills: [`SM`] beside extra-small text, [`MD`] beside
//! small text and in a 14 px icon slot, [`LG`] in the setup rows.

use std::f32::consts::TAU;

/// The ring beside extra-small text.
pub const SM: f32 = 12.0;
/// The ring beside small text, and in a 14 px icon slot.
pub const MD: f32 = 14.0;
/// The ring in the setup rows and the session header.
pub const LG: f32 = 16.0;

/// Line width, the same at every size.
pub const STROKE: f32 = 1.5;
/// How much of the arc's color the track shows. Decoration: the arc alone carries the state.
pub const TRACK_ALPHA: f32 = 0.22;
/// One cycle: the tail goes round twice while the arc swells and shrinks once.
pub const CYCLE_MS: u64 = 2400;
/// The arc's shortest length, as a share of the circle.
pub const SWEEP_MIN: f32 = 0.15;
/// The arc's longest length, as a share of the circle.
pub const SWEEP_MAX: f32 = 0.50;

/// Clear space around the ring in [`svg`]'s picture, on every side.
pub const PICTURE_MARGIN: f32 = 1.0;

const TAIL_TURNS: f32 = 2.0;
/// An arc is drawn in pieces this long at most, so each piece has one way round the circle.
const PIECE: f32 = 0.25;
const MAX_PIECES: u8 = 4;

/// A stretch of the circle, in turns clockwise from 12 o'clock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arc {
    /// Where the arc's tail is.
    pub start: f32,
    /// How long the arc is, as a share of the circle.
    pub sweep: f32,
}

impl Arc {
    /// The whole circle, for the track.
    pub const FULL: Arc = Arc {
        start: 0.0,
        sweep: 1.0,
    };

    /// The angles to draw through, first to last, no two more than a quarter turn apart.
    pub fn stops(self) -> impl Iterator<Item = f32> {
        let sweep = self.sweep.clamp(0.0, 1.0);
        let pieces = (1..=MAX_PIECES)
            .find(|n| sweep <= PIECE * f32::from(*n))
            .unwrap_or(MAX_PIECES);
        (0..=pieces).map(move |i| self.start + sweep * f32::from(i) / f32::from(pieces))
    }
}

/// The arc at `phase` of a cycle, from 0.0 to 1.0.
pub fn arc(phase: f32) -> Arc {
    let (mid, swing) = (
        f32::midpoint(SWEEP_MIN, SWEEP_MAX),
        (SWEEP_MAX - SWEEP_MIN) / 2.0,
    );
    Arc {
        start: TAIL_TURNS * phase,
        sweep: mid + swing * (TAU * phase).sin(),
    }
}

/// The arc with its length held at the middle of its swing while the tail turns as in [`arc`].
///
/// A comparison for the gallery, not the product ring: it tells the arc's changing length apart
/// from the way the arc is drawn.
pub fn steady(phase: f32) -> Arc {
    Arc {
        start: TAIL_TURNS * phase,
        sweep: f32::midpoint(SWEEP_MIN, SWEEP_MAX),
    }
}

/// The point on a unit circle at `turn`, with y growing downward as on screen.
pub fn unit_point(turn: f32) -> (f32, f32) {
    let angle = TAU * turn;
    (angle.sin(), -angle.cos())
}

/// `arc` on a ring of `size`, as an SVG picture for a renderer that draws pictures, not strokes.
///
/// The picture is [`PICTURE_MARGIN`] wider than the ring on every side, so the soft edge of the
/// line is not cut off where the ring meets its box. Only the shape counts: the picture is used
/// as a mask and takes its color where it is drawn.
pub fn svg(size: f32, arc: Arc) -> String {
    let radius = (size - STROKE) / 2.0;
    let size = size + 2.0 * PICTURE_MARGIN;
    let mid = size / 2.0;
    let sweep = arc.sweep.clamp(0.0, 1.0);
    let shape = if sweep >= 1.0 {
        format!(r#"<circle cx="{mid}" cy="{mid}" r="{radius}"/>"#)
    } else {
        let at = |turn: f32| {
            let (x, y) = unit_point(turn);
            (mid + radius * x, mid + radius * y)
        };
        let ((x0, y0), (x1, y1)) = (at(arc.start), at(arc.start + sweep));
        // More than half the circle has to be asked for by name, or the short way round is drawn.
        let long_way = u8::from(sweep > 0.5);
        format!(r#"<path d="M{x0} {y0}A{radius} {radius} 0 {long_way} 1 {x1} {y1}"/>"#)
    };
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {size} {size}" width="{size}" height="{size}" fill="none" stroke="black" stroke-width="{STROKE}">{shape}</svg>"#
    )
}

/// How far below the top of its slot the ring's center sits.
///
/// A slot as tall as the ring centers it. A taller slot, stretched beside text that wrapped,
/// keeps the ring level with the first line instead of the middle of the block.
pub fn center_drop(size: f32, slot_height: f32, line_height: f32) -> f32 {
    slot_height.min(line_height.max(size)) / 2.0
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEPS: u16 = 240;
    const CLOSE: f32 = 1e-4;

    fn phases() -> impl Iterator<Item = f32> {
        (0..=STEPS).map(|i| f32::from(i) / f32::from(STEPS))
    }

    fn head(phase: f32) -> f32 {
        let arc = arc(phase);
        arc.start + arc.sweep
    }

    #[test]
    fn the_still_frame_is_a_third_of_the_circle_from_twelve_oclock() {
        let still = arc(0.0);
        assert!(still.start.abs() < CLOSE, "{still:?}");
        assert!((still.sweep - 0.325).abs() < CLOSE, "{still:?}");
    }

    #[test]
    fn the_arc_length_stays_between_its_bounds_and_reaches_both() {
        let sweeps: Vec<f32> = phases().map(|phase| arc(phase).sweep).collect();
        let shortest = sweeps.iter().copied().fold(f32::INFINITY, f32::min);
        let longest = sweeps.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        assert!((shortest - SWEEP_MIN).abs() < CLOSE, "shortest {shortest}");
        assert!((longest - SWEEP_MAX).abs() < CLOSE, "longest {longest}");
    }

    #[test]
    fn the_head_never_moves_backward() {
        let heads: Vec<f32> = phases().map(head).collect();
        for pair in heads.windows(2) {
            assert!(
                pair[1] > pair[0],
                "head went from {} to {}",
                pair[0],
                pair[1]
            );
        }
    }

    #[test]
    fn a_cycle_ends_where_the_next_one_starts() {
        let (first, last) = (arc(0.0), arc(1.0));
        assert!(last.start.fract().abs() < CLOSE, "{last:?}");
        assert!((last.sweep - first.sweep).abs() < CLOSE, "{last:?}");
    }

    #[test]
    fn turns_run_clockwise_from_twelve_oclock() {
        let cases = [
            (0.0, (0.0, -1.0)),
            (0.25, (1.0, 0.0)),
            (0.5, (0.0, 1.0)),
            (0.75, (-1.0, 0.0)),
        ];
        for (turn, (x, y)) in cases {
            let (px, py) = unit_point(turn);
            assert!((px - x).abs() < CLOSE && (py - y).abs() < CLOSE, "{turn}");
        }
    }

    #[test]
    fn stops_cover_the_arc_in_pieces_of_a_quarter_turn_at_most() {
        let arcs = phases().map(arc).chain([
            Arc::FULL,
            Arc {
                start: 0.3,
                sweep: 0.0,
            },
        ]);
        for arc in arcs {
            let stops: Vec<f32> = arc.stops().collect();
            assert!(stops.len() >= 2, "{arc:?}");
            assert!((stops[0] - arc.start).abs() < CLOSE, "{arc:?}");
            let end = arc.start + arc.sweep;
            assert!((stops[stops.len() - 1] - end).abs() < CLOSE, "{arc:?}");
            for pair in stops.windows(2) {
                assert!(pair[1] - pair[0] <= PIECE + CLOSE, "{arc:?} {stops:?}");
            }
        }
    }

    #[test]
    fn the_track_is_four_quarters() {
        assert_eq!(Arc::FULL.stops().count(), 5);
    }

    #[test]
    fn the_steady_arc_keeps_one_length_and_turns_with_the_morphing_one() {
        for phase in phases() {
            let (steady, morphing) = (steady(phase), arc(phase));
            assert!((steady.sweep - 0.325).abs() < CLOSE, "{phase}: {steady:?}");
            assert!((steady.start - morphing.start).abs() < CLOSE, "{phase}");
        }
        assert_eq!(steady(0.0), arc(0.0), "both hold the same still frame");
    }

    /// The numbers of the one path in `picture`: start point, radii, flags, end point.
    fn path_numbers(picture: &str) -> Vec<f32> {
        let (_, rest) = picture.split_once(r#"<path d="M"#).expect("a path");
        let (d, _) = rest.split_once('"').expect("the end of the path");
        d.split([' ', 'A'])
            .map(|number| number.parse().expect("a number"))
            .collect()
    }

    #[test]
    fn the_picture_of_the_track_is_one_circle_with_clear_space_around_it() {
        let picture = svg(SM, Arc::FULL);
        // A 12 px ring and a margin on each side.
        assert!(picture.contains(r#"viewBox="0 0 14 14""#), "{picture}");
        assert!(
            picture.contains(r#"<circle cx="7" cy="7" r="5.25"/>"#),
            "{picture}"
        );
        assert!(picture.contains(r#"stroke-width="1.5""#), "{picture}");
        assert!(!picture.contains("<path"), "{picture}");
    }

    #[test]
    fn the_picture_of_an_arc_runs_clockwise_between_its_two_ends() {
        let quarter = Arc {
            start: 0.0,
            sweep: 0.25,
        };
        // A 16 px ring sits at the center of an 18 px picture, and the line's middle is 7.25
        // from that center: 12 o'clock, then 3 o'clock.
        let want = [9.0, 1.75, 7.25, 7.25, 0.0, 0.0, 1.0, 16.25, 9.0];
        let got = path_numbers(&svg(LG, quarter));
        assert_eq!(got.len(), want.len(), "{got:?}");
        for (got, want) in got.iter().zip(want) {
            assert!((got - want).abs() < CLOSE, "{got} is not {want}");
        }
    }

    #[test]
    fn the_picture_takes_the_long_way_round_only_past_half_the_circle() {
        let long_way = |sweep: f32| path_numbers(&svg(SM, Arc { start: 0.1, sweep }))[5];
        assert!(long_way(0.325).abs() < CLOSE);
        assert!(long_way(0.5).abs() < CLOSE);
        assert!((long_way(0.6) - 1.0).abs() < CLOSE);
    }

    #[test]
    fn the_ring_stays_level_with_the_first_line() {
        // (ring, slot height, line height) and where the center lands.
        let cases = [
            // A slot the size of the ring, in a row that centers its items.
            ((MD, MD, 22.0), 7.0),
            // A slot stretched to one line of text.
            ((SM, 20.0, 20.0), 10.0),
            // A slot stretched beside two lines: level with the first.
            ((SM, 40.0, 20.0), 10.0),
            // A line shorter than the ring, as in a button: the ring is not pushed out of its slot.
            ((LG, LG, MD), 8.0),
        ];
        for ((size, slot, line), drop) in cases {
            let got = center_drop(size, slot, line);
            assert!((got - drop).abs() < CLOSE, "{size} {slot} {line}: {got}");
        }
    }
}
