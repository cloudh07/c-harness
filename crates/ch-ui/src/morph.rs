//! A mark changing state cell by cell, the way the board's `.g i` transition has it.
//!
//! Each cell fades over [`CELL_FADE_MS`] on a linear clock, cell n starting [`CELL_STAGGER_MS`]
//! after cell n - 1, so a change runs from the top left to the bottom right in
//! [`cell_morph_ms`]. A cell's color and its opacity change apart, as the board's
//! `background-color` and `opacity` do: a cell the new state moves takes the motion's opacity at
//! once, the way a CSS animation outranks a transition, and only its color fades.
//!
//! Colors mix premultiplied, as CSS mixes them, so a translucent unlit cell does not tint the mix
//! with a color nobody saw.
//!
//! [`cell_morph_ms`]: crate::tokens::motion::cell_morph_ms

use std::time::Duration;

use crate::Palette;
use crate::cells::{Frame, OFF_ALPHA, State};
use crate::tokens::motion::{CELL_FADE_MS, CELL_STAGGER_MS, cell_morph_ms};

/// A color as four channels from 0.0 to 1.0, alpha straight, not premultiplied.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Rgba {
    /// `0xRRGGBB` at alpha `a`.
    #[must_use]
    pub fn of(rgb: u32, a: f32) -> Self {
        let channel =
            |shift: u32| f32::from(u8::try_from((rgb >> shift) & 0xFF).unwrap_or(u8::MAX)) / 255.0;
        Self {
            r: channel(16),
            g: channel(8),
            b: channel(0),
            a,
        }
    }

    /// `share` of the way from this color to `to`, mixed premultiplied.
    #[must_use]
    pub fn mix(self, to: Self, share: f32) -> Self {
        let share = share.clamp(0.0, 1.0);
        let a = lerp(self.a, to.a, share);
        if a <= f32::EPSILON {
            return Self { a: 0.0, ..to };
        }
        let channel = |from: f32, into: f32| lerp(from * self.a, into * to.a, share) / a;
        Self {
            r: channel(self.r, to.r),
            g: channel(self.g, to.g),
            b: channel(self.b, to.b),
            a,
        }
    }
}

/// One cell as it is painted: a color, and an opacity laid over it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ink {
    pub color: Rgba,
    pub opacity: f32,
}

impl Ink {
    /// The alpha the cell is painted with.
    #[must_use]
    pub fn alpha(self) -> f32 {
        self.color.a * self.opacity
    }
}

/// The nine cells as painted, cells 1 to 9 at indices 0 to 8.
pub type Inks = [Ink; 9];

/// How the mark paints `frame` of `state`: a lit cell in the state's color at the frame's alpha,
/// an unlit one in the text at [`OFF_ALPHA`], the board's `--cell-off`.
#[must_use]
pub fn inks(state: State, p: &Palette, frame: &Frame) -> Inks {
    let lit = Rgba::of(state.color(p), 1.0);
    let off = Ink {
        color: Rgba::of(p.text, OFF_ALPHA),
        opacity: 1.0,
    };
    frame.map(|shown| {
        shown.map_or(off, |opacity| Ink {
            color: lit,
            opacity,
        })
    })
}

/// How far cell `index` (0 to 8) is through a change `elapsed` after the change began, from 0.0
/// before the cell starts to 1.0 once it has faded.
#[must_use]
pub fn share(index: u8, elapsed: Duration) -> f32 {
    let start = Duration::from_millis(CELL_STAGGER_MS * u64::from(index));
    let fade = Duration::from_millis(CELL_FADE_MS);
    (elapsed.saturating_sub(start).as_secs_f32() / fade.as_secs_f32()).min(1.0)
}

/// The mark `elapsed` into a change from `from` to `to`. `moving` marks the cells the new state's
/// motion drives, as [`State::moving_cells`] gives them.
#[must_use]
pub fn morph(from: &Inks, to: &Inks, moving: [bool; 9], elapsed: Duration) -> Inks {
    std::array::from_fn(|i| {
        let share = share(u8::try_from(i).unwrap_or(u8::MAX), elapsed);
        let (was, will) = (from[i], to[i]);
        Ink {
            color: was.color.mix(will.color, share),
            opacity: if moving[i] {
                will.opacity
            } else {
                lerp(was.opacity, will.opacity, share)
            },
        }
    })
}

/// Whether a change that began `elapsed` ago has finished.
#[must_use]
pub fn over(elapsed: Duration) -> bool {
    elapsed >= Duration::from_millis(cell_morph_ms())
}

fn lerp(from: f32, to: f32, share: f32) -> f32 {
    from + (to - from) * share
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DARK, LIGHT};

    fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    fn same_ink(a: Ink, b: Ink) -> bool {
        let (x, y) = (a.color, b.color);
        close(x.r, y.r)
            && close(x.g, y.g)
            && close(x.b, y.b)
            && close(x.a, y.a)
            && close(a.opacity, b.opacity)
    }

    fn still(state: State) -> Inks {
        inks(state, &LIGHT, &state.still())
    }

    #[test]
    fn each_cell_fades_for_seventy_ms_twenty_after_the_one_before() {
        assert!(close(share(0, ms(0)), 0.0));
        assert!(close(share(0, ms(35)), 0.5));
        assert!(close(share(0, ms(70)), 1.0));
        assert!(close(share(0, ms(500)), 1.0));

        assert!(close(share(4, ms(79)), 0.0), "cell 5 starts at 80 ms");
        assert!(close(share(4, ms(115)), 0.5));

        assert!(close(share(8, ms(160)), 0.0), "cell 9 starts at 160 ms");
        assert!(close(share(8, ms(195)), 0.5));
        assert!(close(share(8, ms(230)), 1.0), "and is done at 230 ms");
    }

    #[test]
    fn a_change_is_over_at_two_hundred_and_thirty_ms() {
        assert!(!over(ms(229)));
        assert!(over(ms(230)));
    }

    #[test]
    fn a_change_starts_where_the_old_state_was_and_ends_on_the_new_one() {
        for (from, to) in [
            (State::Idle, State::NeedsYou),
            (State::NeedsYou, State::Landed),
            (State::Review, State::Failed),
        ] {
            let (a, b) = (still(from), still(to));
            let moving = to.moving_cells();
            let start = morph(&a, &b, moving, ms(0));
            let end = morph(&a, &b, moving, ms(cell_morph_ms()));
            for i in 0..9 {
                assert!(
                    same_ink(start[i], a[i]),
                    "{from:?} to {to:?}, cell {}",
                    i + 1
                );
                assert!(same_ink(end[i], b[i]), "{from:?} to {to:?}, cell {}", i + 1);
            }
        }
    }

    #[test]
    fn the_change_runs_from_the_top_left_to_the_bottom_right() {
        let (a, b) = (still(State::Idle), still(State::NeedsYou));
        let at = morph(&a, &b, State::NeedsYou.moving_cells(), ms(100));
        assert!(same_ink(at[0], b[0]), "cell 1 is done");
        assert!(same_ink(at[8], a[8]), "cell 9 has not started");
        assert!(
            close(at[4].opacity, 1.0) && at[4].color != a[4].color && at[4].color != b[4].color,
            "the centre, lit in both, keeps full opacity while its color moves from faint to amber"
        );
        let shares: Vec<f32> = (0u8..9).map(|cell| share(cell, ms(100))).collect();
        assert!(
            shares.windows(2).all(|pair| pair[0] >= pair[1]),
            "each cell is at least as far on as the next: {shares:?}"
        );
        assert!(shares[2] > 0.0 && shares[2] < 1.0, "cell 3 is part way");
    }

    #[test]
    fn a_cell_the_new_state_moves_takes_its_opacity_at_once_and_fades_only_its_color() {
        let from = still(State::NeedsYou);
        let to = inks(State::Working, &LIGHT, &State::Working.frame(0.3));
        let moving = State::Working.moving_cells();
        let at = morph(&from, &to, moving, ms(0));
        for i in 0..9 {
            if moving[i] {
                assert!(close(at[i].opacity, to[i].opacity), "cell {}", i + 1);
            } else {
                assert!(close(at[i].opacity, from[i].opacity), "cell {}", i + 1);
            }
            assert_eq!(at[i].color, from[i].color, "cell {}", i + 1);
        }
    }

    #[test]
    fn colors_mix_premultiplied() {
        let clear_white = Rgba::of(0xFF_FF_FF, 0.0);
        let black = Rgba::of(0x00_00_00, 1.0);
        let half = clear_white.mix(black, 0.5);
        assert!(close(half.a, 0.5));
        assert!(
            close(half.r, 0.0) && close(half.g, 0.0) && close(half.b, 0.0),
            "a color nobody saw does not tint the mix: {half:?}"
        );

        let off = Rgba::of(LIGHT.text, OFF_ALPHA);
        let amber = Rgba::of(LIGHT.signal, 1.0);
        assert_eq!(off.mix(amber, 0.0), off);
        let end = off.mix(amber, 1.0);
        assert!(close(end.r, amber.r) && close(end.a, 1.0));
    }

    #[test]
    fn unlit_cells_are_the_text_at_a_tenth_and_lit_ones_take_the_frames_alpha() {
        for p in [LIGHT, DARK] {
            let shown = inks(State::Working, &p, &State::Working.frame(0.0));
            assert!(close(shown[4].alpha(), OFF_ALPHA), "the centre is unlit");
            assert_eq!(shown[4].color, Rgba::of(p.text, OFF_ALPHA));
            assert!(close(shown[0].alpha(), 1.0), "the head");
            assert_eq!(shown[0].color, Rgba::of(State::Working.color(&p), 1.0));
        }
    }

    #[test]
    fn channels_read_from_hex() {
        let c = Rgba::of(0xFF_80_00, 0.5);
        assert!(close(c.r, 1.0) && close(c.g, 128.0 / 255.0) && close(c.b, 0.0) && close(c.a, 0.5));
    }
}
