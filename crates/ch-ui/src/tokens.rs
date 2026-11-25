//! Size, type and motion tokens, in logical pixels and milliseconds.
//!
//! These are the numbers every primitive and screen is built from, so a screen never invents a
//! size of its own. Colors live in [`crate::Palette`]; the loading ring's numbers live in
//! [`crate::ring`].

/// A font weight. The app uses these three and no others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weight {
    Regular = 400,
    Medium = 500,
    Semibold = 600,
}

/// One step of the type scale: font size and line height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStyle {
    pub size: f32,
    pub line: f32,
}

/// The type scale. Running text is [`text::UI`]; one-line rows use [`text::ROW`]; replies and the
/// composer use [`text::PROSE`].
pub mod text {
    use super::TextStyle;

    const fn style(size: f32, line: f32) -> TextStyle {
        TextStyle { size, line }
    }

    /// Row subtitles and times, group headers, file counts.
    pub const CAPTION: TextStyle = style(11.0, 16.0);
    /// Checkpoints, the composer tray, summaries, tool output, the top bar's status.
    pub const META: TextStyle = style(12.0, 16.0);
    /// Callouts, the approval card's reason, the empty thread's text.
    pub const UI: TextStyle = style(13.0, 20.0);
    /// Session rows, tool rows, trace rows and the activity line.
    pub const ROW: TextStyle = style(13.0, 16.0);
    /// The prompt, the reply and the composer.
    pub const PROSE: TextStyle = style(14.0, 22.0);
    /// The empty thread's title.
    pub const TITLE: TextStyle = style(16.0, 24.0);
    pub const HEADING: TextStyle = style(20.0, 28.0);

    /// Code blocks, the approval card's command, tool detail.
    pub const MONO: TextStyle = style(12.0, 18.0);
    /// Code block headers and file paths.
    pub const MONO_SMALL: TextStyle = style(11.0, 16.0);
    /// Diff lines.
    pub const DIFF: TextStyle = style(11.0, 18.0);

    /// Labels sit in a box trimmed to cap height and baseline, so their line is their size.
    pub const LABEL: TextStyle = style(13.0, 13.0);
    /// Small buttons and segmented options.
    pub const LABEL_SMALL: TextStyle = style(12.0, 12.0);
    /// Chips and key caps.
    pub const LABEL_TINY: TextStyle = style(11.0, 11.0);

    /// The proportional steps, smallest first.
    pub const SCALE: [TextStyle; 6] = [CAPTION, META, UI, PROSE, TITLE, HEADING];
    /// Every style, for checks that hold across all of them.
    pub const ALL: [TextStyle; 13] = [
        CAPTION,
        META,
        UI,
        ROW,
        PROSE,
        TITLE,
        HEADING,
        MONO,
        MONO_SMALL,
        DIFF,
        LABEL,
        LABEL_SMALL,
        LABEL_TINY,
    ];
}

/// Gaps and padding. Every gap in the app is one of [`space::SCALE`].
pub mod space {
    pub const SCALE: [f32; 8] = [2.0, 4.0, 6.0, 8.0, 12.0, 16.0, 24.0, 32.0];

    pub const PANEL_PADDING: f32 = 12.0;
    pub const ROW_PADDING_X: f32 = 8.0;
    pub const SECTION_GAP: f32 = 16.0;
    /// Between the blocks of the thread.
    pub const MESSAGE_GAP: f32 = 12.0;
    /// Between an icon or mark and its label.
    pub const ICON_GAP: f32 = 6.0;
    /// Between rows of a list.
    pub const ROW_GAP: f32 = 2.0;
}

/// Corner radii. Full rounding is kept for status dots and the round send button; nothing is a
/// pill.
pub mod radius {
    /// Key caps, inline code, skeleton bars.
    pub const KEY: f32 = 4.0;
    /// Small buttons, chips, segments, tool and trace rows.
    pub const SMALL: f32 = 6.0;
    /// Buttons, the segmented track, session rows, callouts, code blocks.
    pub const CONTROL: f32 = 8.0;
    /// The prompt, the approval card, the composer, file cards, the empty thread, dialogs.
    pub const CARD: f32 = 12.0;
}

/// One button size: height, horizontal padding, corner radius and label.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ControlSize {
    pub height: f32,
    pub pad_x: f32,
    pub radius: f32,
    pub label: TextStyle,
}

/// Button sizes. An icon-only button is square at its height.
pub mod button {
    use super::{ControlSize, radius, text};

    pub const SMALL: ControlSize = ControlSize {
        height: 24.0,
        pad_x: 8.0,
        radius: radius::SMALL,
        label: text::LABEL_SMALL,
    };
    pub const MEDIUM: ControlSize = ControlSize {
        height: 28.0,
        pad_x: 10.0,
        radius: radius::CONTROL,
        label: text::LABEL,
    };
    pub const LARGE: ControlSize = ControlSize {
        height: 32.0,
        pad_x: 12.0,
        radius: radius::CONTROL,
        label: text::LABEL,
    };
}

/// Chips: small labels in a hairline box. Only the prompt chip can be pressed.
pub mod chip {
    use super::{ControlSize, height, radius, text};

    /// A label chip's left and right padding; it falls between two steps of the space scale.
    pub const PAD_X: f32 = 7.0;
    /// A prompt chip: pressed like a small button, so it is taller than a label chip, with a
    /// little more room each side.
    pub const PROMPT: ControlSize = ControlSize {
        height: height::PROMPT_CHIP,
        pad_x: 9.0,
        radius: radius::SMALL,
        label: text::LABEL_SMALL,
    };
}

/// Heights of rows and controls.
pub mod height {
    /// A session row with one line.
    pub const NAV_ROW: f32 = 32.0;
    /// A session row with a title and a subtitle.
    pub const NAV_ROW_TWO_LINE: f32 = 44.0;
    /// Tool rows, trace rows and the activity line.
    pub const LIST_ROW: f32 = 28.0;
    pub const CHECKPOINT: f32 = 24.0;
    /// File rows and code block headers.
    pub const FILE_ROW: f32 = 32.0;
    pub const CHIP: f32 = 20.0;
    /// A prompt chip, which can be pressed.
    pub const PROMPT_CHIP: f32 = 24.0;
    pub const KEY: f32 = 18.0;
    /// The segmented control's track; each option is [`SEGMENT`] inside 2 px of padding.
    pub const SEGMENTED: f32 = 28.0;
    pub const SEGMENT: f32 = 24.0;
    pub const INPUT: f32 = 32.0;
    /// The top bar, the sidebar header and panel headers.
    pub const BAR: f32 = 40.0;
    pub const COMPOSER_MIN: f32 = 56.0;
    pub const COMPOSER_TRAY: f32 = 30.0;
    pub const ICON: f32 = 16.0;
    /// The smallest thing a pointer is asked to hit, in both directions.
    pub const TARGET_MIN: f32 = 24.0;

    /// Every row and control a pointer can press.
    pub const PRESSABLE: [f32; 12] = [
        NAV_ROW,
        NAV_ROW_TWO_LINE,
        LIST_ROW,
        CHECKPOINT,
        FILE_ROW,
        PROMPT_CHIP,
        SEGMENT,
        INPUT,
        super::button::SMALL.height,
        super::button::MEDIUM.height,
        super::button::LARGE.height,
        COMPOSER_MIN,
    ];
}

/// Column widths and the window width where panels change shape.
pub mod layout {
    pub const SIDEBAR_MIN: f32 = 200.0;
    pub const SIDEBAR: f32 = 248.0;
    pub const SIDEBAR_MAX: f32 = 360.0;
    /// The sidebar folded to icons.
    pub const RAIL: f32 = 48.0;
    pub const THREAD_MIN: f32 = 480.0;
    /// The reading column and the composer stop growing here.
    pub const THREAD_MAX: f32 = 720.0;
    pub const INSPECTOR_MIN: f32 = 280.0;
    pub const INSPECTOR: f32 = 340.0;
    pub const INSPECTOR_MAX: f32 = 480.0;
    /// Below this window width the inspector floats over the thread.
    pub const INSPECTOR_OVERLAY_BELOW: f32 = 1100.0;
    /// A resize handle draws a hairline and takes the wider hit area.
    pub const HANDLE_LINE: f32 = 1.0;
    pub const HANDLE_HIT: f32 = 6.0;
}

/// The keyboard focus ring, drawn in the accent ink. The composer shows focus with its border
/// instead.
pub mod focus {
    pub const RING: f32 = 2.0;
    /// Buttons and chips draw the ring this far outside their edge.
    pub const OFFSET: f32 = 2.0;
    /// A segmented option sits inside its track, so its ring sits closer.
    pub const SEGMENT_OFFSET: f32 = 1.0;
    /// Rows draw the ring inside their edge, so neighbours never cover it.
    pub const ROW_INSET: f32 = 2.0;
}

/// Opacity of a control that cannot be used right now.
pub mod disabled {
    pub const OPACITY: f32 = 0.45;
    /// The composer stays more legible, since its text may still be read.
    pub const COMPOSER_OPACITY: f32 = 0.6;
}

/// Springs, fades and timing. Nothing but the loading ring runs longer than [`motion::MAX_MS`].
pub mod motion {
    /// A spring; `damping` 1.0 settles without overshoot.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Spring {
        pub response_ms: u64,
        pub damping: f32,
    }

    /// Selection and toggles.
    pub const SNAPPY: Spring = Spring {
        response_ms: 180,
        damping: 1.0,
    };
    /// Expanding a row or a section.
    pub const SMOOTH: Spring = Spring {
        response_ms: 280,
        damping: 1.0,
    };
    /// Toasts and the approval card, nothing else.
    pub const LIVELY: Spring = Spring {
        response_ms: 320,
        damping: 0.85,
    };

    /// A fade in and out, with how far the element rises as it enters.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Fade {
        pub in_ms: u64,
        pub out_ms: u64,
        pub rise: f32,
    }

    /// Hover and pressed tone steps. Pressed is a tone step, never a scale.
    pub const HOVER: Fade = Fade {
        in_ms: 120,
        out_ms: 150,
        rise: 0.0,
    };
    /// Something arriving or leaving the screen.
    pub const PRESENCE: Fade = Fade {
        in_ms: 160,
        out_ms: 140,
        rise: 6.0,
    };

    /// A cubic Bezier timing curve, as in CSS `cubic-bezier(x1, y1, x2, y2)`.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Curve {
        pub ms: u64,
        pub bezier: [f32; 4],
    }

    impl Curve {
        /// How far along the motion is at `x`, the share of [`Curve::ms`] gone by.
        #[must_use]
        pub fn at(self, x: f32) -> f32 {
            cubic_bezier(self.bezier, x)
        }
    }

    /// How long an action that finishes at once, such as a copy, shows its done face before the
    /// button goes back to rest. Not a motion: the face changes in one frame.
    pub const DONE_MS: u64 = 2_000;

    /// The segmented control's thumb: it slides and settles with a slight overshoot.
    pub const THUMB: Curve = Curve {
        ms: 280,
        bezier: [0.3, 1.25, 0.5, 1.0],
    };

    /// CSS `ease-in-out`.
    pub const EASE_IN_OUT: [f32; 4] = [0.42, 0.0, 0.58, 1.0];

    /// CSS `cubic-bezier(x1, y1, x2, y2)` at `x`, clamped to 0..=1. The result is not clamped, so
    /// a curve that overshoots, such as [`THUMB`], returns more than 1 on the way.
    #[must_use]
    pub fn cubic_bezier([x1, y1, x2, y2]: [f32; 4], x: f32) -> f32 {
        // Each axis is B(t) = 3(1-t)^2 t p1 + 3(1-t) t^2 p2 + t^3, with p0 = 0 and p3 = 1.
        let axis = |p1: f32, p2: f32, t: f32| {
            let u = 1.0 - t;
            3.0 * u * u * t * p1 + 3.0 * u * t * t * p2 + t * t * t
        };
        let slope = |p1: f32, p2: f32, t: f32| {
            let u = 1.0 - t;
            3.0 * u * u * p1 + 6.0 * u * t * (p2 - p1) + 3.0 * t * t * (1.0 - p2)
        };
        let x = x.clamp(0.0, 1.0);
        // Newton's method from t = x converges in a few steps for the curves we use; bisection
        // takes over where the slope is too flat to trust.
        let mut t = x;
        for _ in 0..8 {
            let error = axis(x1, x2, t) - x;
            if error.abs() < 1e-6 {
                return axis(y1, y2, t);
            }
            let d = slope(x1, x2, t);
            if d.abs() < 1e-6 {
                break;
            }
            t = (t - error / d).clamp(0.0, 1.0);
        }
        let (mut low, mut high) = (0.0_f32, 1.0_f32);
        t = x;
        for _ in 0..32 {
            let at = axis(x1, x2, t);
            if (at - x).abs() < 1e-6 {
                break;
            }
            if at < x {
                low = t;
            } else {
                high = t;
            }
            t = f32::midpoint(low, high);
        }
        axis(y1, y2, t)
    }

    /// A nine-cell mark changing state: each cell fades linearly, one after another in reading
    /// order.
    pub const CELL_FADE_MS: u64 = 70;
    pub const CELL_STAGGER_MS: u64 = 20;
    pub const CELLS: u64 = 9;

    /// The whole nine-cell change, from the first cell starting to the last one landing.
    #[must_use]
    pub const fn cell_morph_ms() -> u64 {
        CELL_STAGGER_MS * (CELLS - 1) + CELL_FADE_MS
    }

    /// List items enter one after another for the first few only.
    pub const STAGGER_MS: u64 = 24;
    pub const STAGGER_ITEMS: u64 = 6;

    pub const TOOLTIP_DELAY_MS: u64 = 500;
    /// Moving to a neighbour within this time shows its tooltip at once.
    pub const TOOLTIP_GRACE_MS: u64 = 300;

    /// How long a finished action, such as Copied, holds before the control returns.
    pub const DONE_HOLD_MS: u64 = 2000;

    /// The longest interaction motion.
    pub const MAX_MS: u64 = 320;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strictly_increasing(values: &[f32]) -> bool {
        values.windows(2).all(|pair| pair[0] < pair[1])
    }

    #[test]
    fn type_scale_grows_and_every_line_holds_its_text() {
        let sizes: Vec<f32> = text::SCALE.iter().map(|s| s.size).collect();
        assert!(strictly_increasing(&sizes), "{sizes:?}");
        for style in text::ALL {
            assert!(style.line >= style.size, "{style:?}");
        }
    }

    #[test]
    fn text_sizes_stay_between_eleven_and_twenty() {
        for style in text::ALL {
            assert!((11.0..=20.0).contains(&style.size), "{style:?}");
        }
    }

    #[test]
    fn spacing_grows_and_named_gaps_come_from_it() {
        assert!(strictly_increasing(&space::SCALE));
        for gap in [
            space::PANEL_PADDING,
            space::ROW_PADDING_X,
            space::SECTION_GAP,
            space::MESSAGE_GAP,
            space::ICON_GAP,
            space::ROW_GAP,
        ] {
            assert!(space::SCALE.contains(&gap), "{gap} is off the scale");
        }
    }

    #[test]
    fn radii_grow_from_key_to_card() {
        assert!(strictly_increasing(&[
            radius::KEY,
            radius::SMALL,
            radius::CONTROL,
            radius::CARD,
        ]));
    }

    #[test]
    fn button_sizes_grow_and_never_become_pills() {
        let sizes = [button::SMALL, button::MEDIUM, button::LARGE];
        assert!(strictly_increasing(&sizes.map(|s| s.height)));
        assert!(strictly_increasing(&sizes.map(|s| s.pad_x)));
        for size in sizes {
            assert!(size.radius * 2.0 < size.height, "{size:?} is a pill");
            assert!(size.label.size < size.height, "{size:?}");
        }
    }

    #[test]
    fn a_prompt_chip_is_a_taller_chip_with_more_room() {
        let prompt = chip::PROMPT;
        assert!(prompt.height > height::CHIP);
        assert!(prompt.pad_x > chip::PAD_X);
        assert!(prompt.label.size > text::LABEL_TINY.size);
        assert!(prompt.radius * 2.0 < prompt.height, "a pill");
        assert!(height::PRESSABLE.contains(&prompt.height));
    }

    #[test]
    fn every_pressable_thing_is_big_enough_to_hit() {
        for h in height::PRESSABLE {
            assert!(h >= height::TARGET_MIN, "{h}");
        }
        assert_eq!(height::INPUT, button::LARGE.height);
        // The track's 2 px of padding on each side holds the option.
        const { assert!(height::SEGMENT + 4.0 <= height::SEGMENTED) };
    }

    #[test]
    fn panel_widths_hold_their_order() {
        assert!(strictly_increasing(&[
            layout::RAIL,
            layout::SIDEBAR_MIN,
            layout::SIDEBAR,
            layout::SIDEBAR_MAX,
        ]));
        assert!(strictly_increasing(&[
            layout::INSPECTOR_MIN,
            layout::INSPECTOR,
            layout::INSPECTOR_MAX,
        ]));
        assert!(strictly_increasing(&[
            layout::THREAD_MIN,
            layout::THREAD_MAX
        ]));
        assert!(strictly_increasing(&[
            layout::HANDLE_LINE,
            layout::HANDLE_HIT
        ]));
        // Sidebar, thread and docked inspector fit at the width where the inspector docks.
        let docked = layout::SIDEBAR_MIN + layout::THREAD_MIN + layout::INSPECTOR_MIN;
        assert!(docked <= layout::INSPECTOR_OVERLAY_BELOW, "{docked}");
    }

    #[test]
    fn no_interaction_motion_runs_past_the_ceiling() {
        let springs = [motion::SNAPPY, motion::SMOOTH, motion::LIVELY];
        for spring in springs {
            assert!(spring.response_ms <= motion::MAX_MS, "{spring:?}");
            assert!(spring.damping > 0.0 && spring.damping <= 1.0, "{spring:?}");
        }
        let durations = [
            motion::HOVER.in_ms,
            motion::HOVER.out_ms,
            motion::PRESENCE.in_ms,
            motion::PRESENCE.out_ms,
            motion::THUMB.ms,
            motion::cell_morph_ms(),
            motion::STAGGER_MS * motion::STAGGER_ITEMS + motion::PRESENCE.in_ms,
        ];
        for ms in durations {
            assert!(ms <= motion::MAX_MS, "{ms}");
        }
        assert!([motion::TOOLTIP_GRACE_MS, motion::TOOLTIP_DELAY_MS].is_sorted());
    }

    #[test]
    fn a_done_face_stays_long_enough_to_read() {
        // The board's caption: "Done, for two seconds".
        assert_eq!(motion::DONE_MS, 2_000);
        const { assert!(motion::DONE_MS > motion::MAX_MS) };
    }

    #[test]
    fn a_nine_cell_change_is_over_in_230_ms() {
        assert_eq!(motion::cell_morph_ms(), 230);
    }

    #[test]
    fn only_the_lively_spring_and_the_thumb_overshoot() {
        let critically_damped = [motion::SNAPPY, motion::SMOOTH];
        for spring in critically_damped {
            assert!((spring.damping - 1.0).abs() < f32::EPSILON, "{spring:?}");
        }
        assert!([motion::LIVELY.damping, 1.0].is_sorted());
        let [x1, y1, x2, y2] = motion::THUMB.bezier;
        assert!((0.0..=1.0).contains(&x1) && (0.0..=1.0).contains(&x2));
        assert!(y1 > 1.0 && (y2 - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn disabled_controls_fade_but_stay_visible() {
        for opacity in [disabled::OPACITY, disabled::COMPOSER_OPACITY] {
            assert!((0.3..1.0).contains(&opacity), "{opacity}");
        }
    }

    #[test]
    fn weights_are_the_three_css_steps() {
        assert_eq!(
            [Weight::Regular, Weight::Medium, Weight::Semibold].map(|w| w as u16),
            [400, 500, 600]
        );
    }

    #[test]
    fn a_curve_starts_at_zero_and_lands_on_one() {
        for curve in [motion::EASE_IN_OUT, motion::THUMB.bezier] {
            assert!(motion::cubic_bezier(curve, 0.0).abs() < 1e-4, "{curve:?}");
            assert!(
                (motion::cubic_bezier(curve, 1.0) - 1.0).abs() < 1e-4,
                "{curve:?}"
            );
        }
    }

    #[test]
    fn ease_in_out_is_half_way_at_half_time_and_slow_at_both_ends() {
        let ease = |x| motion::cubic_bezier(motion::EASE_IN_OUT, x);
        assert!((ease(0.5) - 0.5).abs() < 1e-4);
        assert!(ease(0.1) < 0.1, "slow start: {}", ease(0.1));
        assert!(ease(0.9) > 0.9, "slow landing: {}", ease(0.9));
        // The browser's ease-in-out reads about 0.129 at a quarter of the way.
        assert!((ease(0.25) - 0.129).abs() < 0.002, "{}", ease(0.25));
    }

    #[test]
    fn the_thumb_passes_its_target_and_comes_back() {
        let peak = (1..100u8)
            .map(|step| motion::THUMB.at(f32::from(step) / 100.0))
            .fold(0.0_f32, f32::max);
        assert!(peak > 1.0 && peak < 1.1, "overshoot {peak}");
        assert!((motion::THUMB.at(1.0) - 1.0).abs() < 1e-4);
    }

    #[test]
    fn a_curve_holds_its_ends_outside_zero_to_one() {
        assert!(motion::cubic_bezier(motion::EASE_IN_OUT, -0.5).abs() < 1e-4);
        assert!((motion::cubic_bezier(motion::EASE_IN_OUT, 1.5) - 1.0).abs() < 1e-4);
    }
}
