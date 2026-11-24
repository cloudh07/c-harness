//! What a button looks like in each tone and pointer state, as plain colors.
//!
//! The live button's hover and press styles and the gallery's still specimens both read
//! [`look`], so a state shown in the gallery is the state the app draws.

use ch_ui::Palette;

/// How loud a button is. Each screen has at most one `Primary`, picked by what the session
/// needs next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Primary,
    Plain,
    Danger,
    /// No fill or border until hovered. For icon buttons in toolbars.
    Ghost,
    /// The prompt chip: a hairline edge, no fill until hovered, muted words. Not a button tone,
    /// so it is left out of [`Tone::ALL`] and the button grid.
    Chip,
}

impl Tone {
    /// The button tones, in the board's order.
    pub const ALL: [Tone; 4] = [Tone::Primary, Tone::Plain, Tone::Ghost, Tone::Danger];
}

/// Where the pointer is. Pressed changes the tone; nothing scales.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Rest,
    Hover,
    Pressed,
}

#[cfg(test)]
impl Press {
    pub const ALL: [Press; 3] = [Press::Rest, Press::Hover, Press::Pressed];
}

/// Fill, edge and label color. `None` leaves the fill or edge transparent, so the button sits on
/// whatever is under it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    pub fill: Option<u32>,
    pub border: Option<u32>,
    pub text: u32,
}

/// The look of a `tone` button with the pointer at `press`.
///
/// Danger's hover and press are not drawn on the board; they take the plain button's steps and
/// keep the red label.
pub fn look(p: Palette, tone: Tone, press: Press) -> Look {
    let step = |rest: Option<u32>| match press {
        Press::Rest => rest,
        Press::Hover => Some(p.hover),
        Press::Pressed => Some(p.active),
    };
    // The quiet tones mute their words until the pointer is on them.
    let quiet_text = if press == Press::Rest {
        p.text_muted
    } else {
        p.text
    };
    match tone {
        Tone::Primary => Look {
            fill: Some(match press {
                Press::Rest => p.primary,
                Press::Hover => p.primary_hover(),
                Press::Pressed => p.primary_pressed(),
            }),
            border: None,
            text: p.on_primary,
        },
        Tone::Plain => Look {
            fill: step(Some(p.elevated)),
            border: Some(p.border_strong),
            text: p.text,
        },
        Tone::Danger => Look {
            fill: step(Some(p.elevated)),
            border: Some(p.border_strong),
            text: p.danger,
        },
        Tone::Ghost => Look {
            fill: step(None),
            border: None,
            text: quiet_text,
        },
        Tone::Chip => Look {
            fill: step(None),
            border: Some(p.border),
            text: quiet_text,
        },
    }
}

/// The states the gallery lays out for each tone, in the board's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    Default,
    Hover,
    Pressed,
    Focused,
    Loading,
    Disabled,
}

impl Shown {
    pub const ALL: [Shown; 6] = [
        Shown::Default,
        Shown::Hover,
        Shown::Pressed,
        Shown::Focused,
        Shown::Loading,
        Shown::Disabled,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Shown::Default => "Default",
            Shown::Hover => "Hover",
            Shown::Pressed => "Pressed",
            Shown::Focused => "Focused",
            Shown::Loading => "Loading",
            Shown::Disabled => "Disabled",
        }
    }

    /// The pointer state whose colors this state is drawn in.
    pub const fn press(self) -> Press {
        match self {
            Shown::Hover => Press::Hover,
            Shown::Pressed => Press::Pressed,
            Shown::Default | Shown::Focused | Shown::Loading | Shown::Disabled => Press::Rest,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ch_ui::{DARK, LIGHT, contrast_ratio};

    const MIN_TEXT_CONTRAST: f64 = 4.5;
    /// Every tone [`look`] draws: the buttons and the prompt chip.
    const ALL_LOOKS: [Tone; 5] = [
        Tone::Primary,
        Tone::Plain,
        Tone::Ghost,
        Tone::Danger,
        Tone::Chip,
    ];

    #[test]
    fn every_label_reads_in_every_state_on_every_ground() {
        for p in [LIGHT, DARK] {
            for tone in ALL_LOOKS {
                for press in Press::ALL {
                    let l = look(p, tone, press);
                    let grounds = l
                        .fill
                        .map_or(vec![p.bg, p.surface, p.elevated], |f| vec![f]);
                    for ground in grounds {
                        let ratio = contrast_ratio(l.text, ground);
                        assert!(
                            ratio >= MIN_TEXT_CONTRAST,
                            "{tone:?} {press:?} dark={}: {ratio:.2} on {ground:06X}",
                            p.is_dark()
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn rest_hover_and_pressed_differ_for_every_tone() {
        for p in [LIGHT, DARK] {
            for tone in ALL_LOOKS {
                let [rest, hover, pressed] = Press::ALL.map(|press| look(p, tone, press));
                assert_ne!(rest, hover, "{tone:?} hover");
                assert_ne!(hover, pressed, "{tone:?} pressed");
                assert_ne!(rest, pressed, "{tone:?} rest and pressed");
            }
        }
    }

    #[test]
    fn pressing_changes_the_fill_not_the_edge() {
        for p in [LIGHT, DARK] {
            for tone in ALL_LOOKS {
                let rest = look(p, tone, Press::Rest);
                for press in [Press::Hover, Press::Pressed] {
                    assert_eq!(
                        look(p, tone, press).border,
                        rest.border,
                        "{tone:?} {press:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn only_quiet_buttons_wait_for_the_pointer_to_get_a_fill() {
        for p in [LIGHT, DARK] {
            for tone in [Tone::Ghost, Tone::Chip] {
                assert_eq!(look(p, tone, Press::Rest).fill, None, "{tone:?}");
            }
            for tone in [Tone::Primary, Tone::Plain, Tone::Danger] {
                assert!(look(p, tone, Press::Rest).fill.is_some(), "{tone:?}");
            }
        }
    }

    /// The board's `.chip.pick`: a hairline box with muted words that brighten under the
    /// pointer, filled only on hover and press.
    #[test]
    fn a_prompt_chip_keeps_its_hairline_and_brightens_its_words_under_the_pointer() {
        for p in [LIGHT, DARK] {
            for press in Press::ALL {
                assert_eq!(
                    look(p, Tone::Chip, press).border,
                    Some(p.border),
                    "{press:?}"
                );
            }
            assert_eq!(look(p, Tone::Chip, Press::Rest).text, p.text_muted);
            assert_eq!(look(p, Tone::Chip, Press::Hover).text, p.text);
            assert_eq!(look(p, Tone::Chip, Press::Hover).fill, Some(p.hover));
            assert_eq!(look(p, Tone::Chip, Press::Pressed).fill, Some(p.active));
        }
    }

    #[test]
    fn the_button_grid_leaves_the_chip_out() {
        assert!(!Tone::ALL.contains(&Tone::Chip));
        assert!(
            ALL_LOOKS
                .iter()
                .all(|tone| *tone == Tone::Chip || Tone::ALL.contains(tone))
        );
    }

    /// An icon follows its label on hover but cannot follow it on press, so the two must match.
    #[test]
    fn pressing_keeps_the_hover_label_color() {
        for p in [LIGHT, DARK] {
            for tone in ALL_LOOKS {
                assert_eq!(
                    look(p, tone, Press::Pressed).text,
                    look(p, tone, Press::Hover).text,
                    "{tone:?}"
                );
            }
        }
    }

    #[test]
    fn danger_is_named_by_its_label_alone() {
        for p in [LIGHT, DARK] {
            let danger = look(p, Tone::Danger, Press::Rest);
            let plain = look(p, Tone::Plain, Press::Rest);
            assert_eq!(danger.fill, plain.fill);
            assert_eq!(danger.border, plain.border);
            assert_eq!(danger.text, p.danger);
        }
    }

    #[test]
    fn states_draw_in_the_colors_of_their_pointer_state() {
        assert_eq!(
            Shown::ALL.map(Shown::press),
            [
                Press::Rest,
                Press::Hover,
                Press::Pressed,
                Press::Rest,
                Press::Rest,
                Press::Rest,
            ]
        );
    }
}
