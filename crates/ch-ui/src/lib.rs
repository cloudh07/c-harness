//! Color tokens as `0xRRGGBB`, and the WCAG contrast math that checks them.
//!
//! Neutrals are a cool grey and the accent is ink, so a hue on screen always means something:
//! [`Palette::signal`] (amber) marks the one thing that needs the user, [`Palette::danger`] marks a
//! failure, and [`Palette::success`] and the diff tints appear inside diffs. Each theme carries its
//! own shades: the light theme uses darker ones, because the bright shades that read well on
//! near-black fall under 3:1 on white.
//!
//! The tests hold these lines on every surface, in both themes:
//!
//! - body and muted text, and every status color used as label text, reach 4.5:1;
//! - faint text reaches 3:1, so it only carries hints a reader can do without;
//! - a status or tool icon on its own [`TINT`] chip reaches 3:1, and text never sits on a chip;
//! - a status mark and muted text still read on a selected row;
//! - the label on a primary button reaches 4.5:1 on its fill, at rest and pressed;
//! - the composer's focus border reaches 3:1, since it has no ring;
//! - the brand mark's lanes step down in contrast from the outer arc in.
//!
//! [`cells`] holds the nine-cell mark's states, sizes and motion; [`morph`] holds how a mark
//! changes from one state to another; [`cell_row`] holds the rows of small cells (context meter,
//! risk, trace strip); [`ring`] holds the loading ring's sizes and motion; [`tokens`] holds type,
//! spacing, radii, heights, layout widths, focus and motion; [`thread`] holds the thread's own
//! measures and the tape of cells under a trace's mark.

pub mod cell_row;
pub mod cells;
pub mod morph;
pub mod ring;
pub mod thread;
pub mod tokens;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    Dark,
    Light,
}

/// The three arcs and the core of the brand mark, outermost first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mark {
    pub outer: u32,
    pub middle: u32,
    pub inner: u32,
    pub core: u32,
}

/// One drop shadow straight down, with no spread: `0 y blur` in a color at `alpha` percent.
/// Whole percents keep the board's values exact and the palette comparable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shadow {
    pub y: u8,
    pub blur: u8,
    pub color: u32,
    pub alpha: u8,
}

impl Shadow {
    const fn new(y: u8, blur: u8, color: u32, alpha: u8) -> Self {
        Self {
            y,
            blur,
            color,
            alpha,
        }
    }

    /// The alpha as a fraction, for drawing.
    #[must_use]
    pub fn opacity(self) -> f32 {
        f32::from(self.alpha) / 100.0
    }
}

/// The shadows under raised things in dark: black, stronger than in light.
const DARK_SHADE: u32 = 0x00_0000;
/// The shadows under raised things in light: the darkest neutral, not black.
const LIGHT_SHADE: u32 = 0x18_181B;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    pub theme: Theme,
    /// The thread and the main column.
    pub bg: u32,
    /// The sidebar and side panels.
    pub surface: u32,
    /// Cards, inputs and menus.
    pub elevated: u32,
    /// A hovered row or control.
    pub hover: u32,
    /// A selected row or a pressed control. A selected row shows its status as a mark and turns
    /// its subtitle muted, so no colored text sits on this fill.
    pub active: u32,
    pub border: u32,
    /// The composer's resting border, and controls that need a firmer edge.
    pub border_strong: u32,
    /// The composer's border while it has focus; it shows focus this way instead of a ring.
    pub border_focus: u32,
    pub text: u32,
    pub text_muted: u32,
    pub text_faint: u32,
    /// The fill of the one primary button on a screen.
    pub primary: u32,
    pub on_primary: u32,
    /// Focus rings and text selection, nothing else. It is ink, never a hue.
    pub accent: u32,
    /// Amber: the one thing that needs the user, and nothing else.
    pub signal: u32,
    /// A failure, and lines a diff removes from a count.
    pub danger: u32,
    /// Lines a diff adds, in counts. Landed and passed results stay neutral.
    pub success: u32,
    /// The fill behind an added diff line.
    pub add: u32,
    /// The fill behind a removed diff line.
    pub del: u32,
    /// The segmented control's track.
    pub track: u32,
    /// The segmented control's thumb. Its shadow, not its color, sets it apart from the track.
    pub thumb: u32,
    /// Under the thumb of a segmented control.
    pub thumb_shadow: Shadow,
    /// Under the approval card and the composer: a close shadow, then a soft one.
    pub shadow: [Shadow; 2],
    /// Under the composer while it has focus, a little deeper than [`Palette::shadow`].
    pub shadow_focus: [Shadow; 2],
    pub mark: Mark,
    status: [u32; Status::ALL.len()],
    tools: [u32; ToolGroup::ALL.len()],
}

/// How strongly a status or tool color tints the chip behind its icon.
pub const TINT: f32 = 0.14;

/// How far the primary fill moves toward the background on hover and on press.
const PRIMARY_HOVER_MIX: f32 = 0.86;
const PRIMARY_PRESSED_MIX: f32 = 0.72;
/// An unlit cell of the nine-cell mark: text at this strength over the background.
const CELL_OFF_MIX: f32 = cells::OFF_ALPHA;

const DARK_TEXT: u32 = 0xEDEDF0;
const DARK_MUTED: u32 = 0xA1A1AA;
const DARK_FAINT: u32 = 0x898994;
const DARK_SIGNAL: u32 = 0xE2A53D;
const DARK_DANGER: u32 = 0xF27878;
const DARK_SUCCESS: u32 = 0x58C27D;

pub const DARK: Palette = Palette {
    theme: Theme::Dark,
    bg: 0x141416,
    surface: 0x0F0F11,
    elevated: 0x1B1B1F,
    hover: 0x212125,
    active: 0x2A2A2F,
    border: 0x25252A,
    border_strong: 0x35353B,
    border_focus: 0x6E6E78,
    text: DARK_TEXT,
    text_muted: DARK_MUTED,
    text_faint: DARK_FAINT,
    primary: 0xE4E4E7,
    on_primary: 0x18181B,
    accent: DARK_TEXT,
    signal: DARK_SIGNAL,
    danger: DARK_DANGER,
    success: DARK_SUCCESS,
    add: 0x25362E,
    del: 0x3D2A2D,
    track: 0x212125,
    thumb: 0x34343A,
    thumb_shadow: Shadow::new(1, 2, DARK_SHADE, 40),
    shadow: [
        Shadow::new(1, 2, DARK_SHADE, 30),
        Shadow::new(4, 12, DARK_SHADE, 20),
    ],
    shadow_focus: [
        Shadow::new(1, 2, DARK_SHADE, 36),
        Shadow::new(6, 14, DARK_SHADE, 28),
    ],
    mark: Mark {
        outer: DARK_TEXT,
        middle: DARK_MUTED,
        inner: DARK_FAINT,
        core: DARK_TEXT,
    },
    // Same order as `Status::ALL`.
    status: [
        DARK_SIGNAL,
        0x60A5FA,
        0x22D3EE,
        DARK_SUCCESS,
        DARK_DANGER,
        0xA1A1AA,
        0xFB923C,
    ],
    // Same order as `ToolGroup::ALL`.
    tools: [
        0x38BDF8, 0xA78BFA, 0xA3E635, 0x818CF8, 0xF472B6, 0x2DD4BF, 0xA1A1AA,
    ],
};

const LIGHT_TEXT: u32 = 0x18181B;
const LIGHT_MUTED: u32 = 0x5C5C66;
const LIGHT_FAINT: u32 = 0x6B6B76;
// Light signal, success, running and near-cap are a step darker than board v8 (B45309, 15803D,
// 2563EB, C2410C) at the same hue: the board's shades fall to 4.3:1 as label text on its hover.
const LIGHT_SIGNAL: u32 = 0xAE5009;
const LIGHT_DANGER: u32 = 0xB91C1C;
const LIGHT_SUCCESS: u32 = 0x147C3B;

pub const LIGHT: Palette = Palette {
    theme: Theme::Light,
    bg: 0xFFFFFF,
    surface: 0xF6F6F7,
    elevated: 0xFFFFFF,
    hover: 0xEDEDF0,
    active: 0xE4E4E8,
    border: 0xE6E6EA,
    border_strong: 0xD5D5DB,
    border_focus: 0x8A8A95,
    text: LIGHT_TEXT,
    text_muted: LIGHT_MUTED,
    text_faint: LIGHT_FAINT,
    primary: LIGHT_TEXT,
    on_primary: 0xFAFAFA,
    accent: LIGHT_TEXT,
    signal: LIGHT_SIGNAL,
    danger: LIGHT_DANGER,
    success: LIGHT_SUCCESS,
    add: 0xE8F2EC,
    del: 0xF9EBEB,
    track: 0xEDEDF0,
    thumb: 0xFFFFFF,
    thumb_shadow: Shadow::new(1, 2, LIGHT_SHADE, 12),
    shadow: [
        Shadow::new(1, 2, LIGHT_SHADE, 5),
        Shadow::new(4, 12, LIGHT_SHADE, 4),
    ],
    shadow_focus: [
        Shadow::new(1, 2, LIGHT_SHADE, 7),
        Shadow::new(6, 14, LIGHT_SHADE, 8),
    ],
    mark: Mark {
        outer: LIGHT_TEXT,
        middle: LIGHT_MUTED,
        inner: LIGHT_FAINT,
        core: LIGHT_TEXT,
    },
    status: [
        LIGHT_SIGNAL,
        0x2462E7,
        0x0E7490,
        LIGHT_SUCCESS,
        LIGHT_DANGER,
        0x52525B,
        0xC0400C,
    ],
    tools: [
        0x0369A1, 0x6D28D9, 0x4D7C0F, 0x4338CA, 0xBE185D, 0x0F766E, 0x52525B,
    ],
};

impl Palette {
    pub const fn for_theme(theme: Theme) -> Self {
        match theme {
            Theme::Dark => DARK,
            Theme::Light => LIGHT,
        }
    }

    pub const fn is_dark(&self) -> bool {
        matches!(self.theme, Theme::Dark)
    }

    pub const fn status(&self, status: Status) -> u32 {
        self.status[status as usize]
    }

    pub const fn tool(&self, group: ToolGroup) -> u32 {
        self.tools[group as usize]
    }

    /// The chip behind a status or tool icon, as painted on `under`.
    pub fn chip(&self, color: u32, under: u32) -> u32 {
        blend(color, under, TINT)
    }

    /// The primary fill under the pointer: a tone step, never a scale.
    pub fn primary_hover(&self) -> u32 {
        blend(self.primary, self.bg, PRIMARY_HOVER_MIX)
    }

    /// The primary fill while pressed.
    pub fn primary_pressed(&self) -> u32 {
        blend(self.primary, self.bg, PRIMARY_PRESSED_MIX)
    }

    /// An unlit cell of the nine-cell mark.
    pub fn cell_off(&self) -> u32 {
        blend(self.text, self.bg, CELL_OFF_MIX)
    }
}

/// Session states. Amber marks "needs you" everywhere, so the one thing that wants the user is
/// the one thing in that color.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Status {
    NeedsYou,
    Running,
    Review,
    Done,
    Error,
    Idle,
    NearCap,
}

impl Status {
    pub const ALL: [Status; 7] = [
        Status::NeedsYou,
        Status::Running,
        Status::Review,
        Status::Done,
        Status::Error,
        Status::Idle,
        Status::NearCap,
    ];
}

/// What kind of work a tool call does, read from the tool's name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ToolGroup {
    Read,
    Edit,
    Shell,
    Web,
    Mcp,
    Agent,
    Other,
}

const READ_TOOLS: &[&str] = &["read", "grep", "find", "ls", "glob", "search"];
const EDIT_TOOLS: &[&str] = &["edit", "write", "apply_patch", "ast_edit", "notebook_edit"];
const SHELL_TOOLS: &[&str] = &["bash", "eval", "shell", "exec"];
const WEB_TOOLS: &[&str] = &["web_search", "web_fetch", "fetch", "browser"];
const AGENT_TOOLS: &[&str] = &["task", "agent", "subagent"];
const MCP_PREFIX: &str = "mcp__";

impl ToolGroup {
    pub const ALL: [ToolGroup; 7] = [
        ToolGroup::Read,
        ToolGroup::Edit,
        ToolGroup::Shell,
        ToolGroup::Web,
        ToolGroup::Mcp,
        ToolGroup::Agent,
        ToolGroup::Other,
    ];

    pub fn of(tool: &str) -> Self {
        let name = tool.trim().to_ascii_lowercase();
        let name = name.as_str();
        if name.starts_with(MCP_PREFIX) {
            ToolGroup::Mcp
        } else if READ_TOOLS.contains(&name) {
            ToolGroup::Read
        } else if EDIT_TOOLS.contains(&name) {
            ToolGroup::Edit
        } else if SHELL_TOOLS.contains(&name) {
            ToolGroup::Shell
        } else if WEB_TOOLS.contains(&name) {
            ToolGroup::Web
        } else if AGENT_TOOLS.contains(&name) {
            ToolGroup::Agent
        } else {
            ToolGroup::Other
        }
    }
}

/// `fg` laid over `bg` at `alpha`, the way a translucent fill is painted.
pub fn blend(fg: u32, bg: u32, alpha: f32) -> u32 {
    let alpha = alpha.clamp(0.0, 1.0);
    [16, 8, 0].into_iter().fold(0, |out, shift| {
        let f = f32::from(u8::try_from((fg >> shift) & 0xFF).unwrap_or(u8::MAX));
        let b = f32::from(u8::try_from((bg >> shift) & 0xFF).unwrap_or(u8::MAX));
        let mixed = (f * alpha + b * (1.0 - alpha)).round().clamp(0.0, 255.0);
        // In range after the clamp, so the cast cannot truncate.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let channel = mixed as u32;
        out | (channel << shift)
    })
}

/// WCAG 2.2 contrast ratio between two `0xRRGGBB` colors.
pub fn contrast_ratio(a: u32, b: u32) -> f64 {
    let (la, lb) = (relative_luminance(a), relative_luminance(b));
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

fn relative_luminance(rgb: u32) -> f64 {
    let channel = |shift: u32| {
        let c = f64::from((rgb >> shift) & 0xFF) / 255.0;
        if c <= 0.040_45 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const AA_TEXT: f64 = 4.5;
    const NON_TEXT: f64 = 3.0;
    const THEMES: [(&str, Palette); 2] = [("dark", DARK), ("light", LIGHT)];

    fn surfaces(p: &Palette) -> [(&'static str, u32); 4] {
        [
            ("bg", p.bg),
            ("surface", p.surface),
            ("elevated", p.elevated),
            ("hover", p.hover),
        ]
    }

    fn assert_on_every_surface(p: &Palette, theme: &str, name: &str, fg: u32, min: f64) {
        for (bg_name, bg) in surfaces(p) {
            let ratio = contrast_ratio(fg, bg);
            assert!(
                ratio >= min,
                "{theme} {name} on {bg_name} is {ratio:.2}:1, needs {min}:1"
            );
        }
    }

    #[test]
    fn shadows_match_the_board() {
        let thumb = |p: Palette| (p.thumb_shadow.y, p.thumb_shadow.blur, p.thumb_shadow.alpha);
        assert_eq!(thumb(LIGHT), (1, 2, 12));
        assert_eq!(thumb(DARK), (1, 2, 40));
        let pair = |s: [Shadow; 2]| s.map(|s| (s.y, s.blur, s.alpha));
        assert_eq!(pair(LIGHT.shadow), [(1, 2, 5), (4, 12, 4)]);
        assert_eq!(pair(DARK.shadow), [(1, 2, 30), (4, 12, 20)]);
        assert_eq!(pair(LIGHT.shadow_focus), [(1, 2, 7), (6, 14, 8)]);
        assert_eq!(pair(DARK.shadow_focus), [(1, 2, 36), (6, 14, 28)]);
    }

    #[test]
    fn every_shadow_is_a_neutral_shade_that_shows() {
        for (theme, p) in THEMES {
            let shade = if theme == "dark" {
                0x00_0000
            } else {
                0x18_181B
            };
            let all = [p.thumb_shadow]
                .into_iter()
                .chain(p.shadow)
                .chain(p.shadow_focus);
            for s in all {
                assert_eq!(s.color, shade, "{theme} {s:?}");
                assert!(s.alpha > 0 && s.alpha <= 100, "{theme} {s:?}");
                assert!(s.opacity() > 0.0 && s.opacity() <= 1.0, "{theme} {s:?}");
            }
        }
    }

    #[test]
    fn a_focused_shadow_is_deeper_than_a_resting_one() {
        for (theme, p) in THEMES {
            for (rest, focus) in p.shadow.iter().zip(p.shadow_focus) {
                assert!(focus.alpha > rest.alpha, "{theme}");
                assert!(focus.y >= rest.y && focus.blur >= rest.blur, "{theme}");
            }
        }
    }

    #[test]
    fn contrast_matches_known_extremes() {
        assert!((contrast_ratio(0x000000, 0xFFFFFF) - 21.0).abs() < 1e-9);
        assert!((contrast_ratio(0x777777, 0x777777) - 1.0).abs() < 1e-9);
        assert!((contrast_ratio(0x777777, 0xFFFFFF) - 4.48).abs() < 0.01);
    }

    #[test]
    fn blend_paints_like_a_translucent_fill() {
        assert_eq!(blend(0xFFFFFF, 0x000000, 0.0), 0x000000);
        assert_eq!(blend(0xFFFFFF, 0x000000, 1.0), 0xFFFFFF);
        assert_eq!(blend(0xFFFFFF, 0x000000, 0.5), 0x808080);
        assert_eq!(blend(0xFF0000, 0x0000FF, 0.25), 0x4000BF);
    }

    #[test]
    fn text_tokens_meet_their_floor_on_every_surface() {
        for (theme, p) in THEMES {
            assert_on_every_surface(&p, theme, "text", p.text, AA_TEXT);
            assert_on_every_surface(&p, theme, "text_muted", p.text_muted, AA_TEXT);
            assert_on_every_surface(&p, theme, "text_faint", p.text_faint, NON_TEXT);
            assert_on_every_surface(&p, theme, "accent", p.accent, NON_TEXT);
        }
    }

    /// The board's promise under its ramp: text is 7:1 or better on every ground, muted and faint
    /// text 4.5:1 or better. The grounds are the shell, the canvas and a raised card.
    #[test]
    fn text_meets_the_boards_ratios_on_every_ground() {
        const TEXT: f64 = 7.0;
        for (theme, p) in THEMES {
            for (ground, bg) in [
                ("shell", p.surface),
                ("canvas", p.bg),
                ("raised", p.elevated),
            ] {
                for (name, fg, min) in [
                    ("text", p.text, TEXT),
                    ("muted", p.text_muted, AA_TEXT),
                    ("faint", p.text_faint, AA_TEXT),
                ] {
                    let ratio = contrast_ratio(fg, bg);
                    assert!(
                        ratio >= min,
                        "{theme} {name} on {ground} is {ratio:.2}:1, needs {min}:1"
                    );
                }
            }
        }
    }

    /// The board's ramp: closer is never darker, so the shell sits under the canvas and a raised
    /// card is no darker than the canvas. In light both are white, as the board sets them, and the
    /// card's edge sets it apart.
    #[test]
    fn closer_is_never_darker_in_either_theme() {
        for (theme, p) in THEMES {
            let [shell, canvas, raised] = [p.surface, p.bg, p.elevated].map(relative_luminance);
            assert!(
                shell < canvas && canvas <= raised,
                "{theme}: {shell} {canvas} {raised}"
            );
        }
        assert_eq!(LIGHT.bg, LIGHT.elevated);
        assert!(relative_luminance(DARK.bg) < relative_luminance(DARK.elevated));
    }

    #[test]
    fn every_status_reads_as_label_text_on_every_surface() {
        for (theme, p) in THEMES {
            for s in Status::ALL {
                assert_on_every_surface(&p, theme, &format!("{s:?}"), p.status(s), AA_TEXT);
            }
        }
    }

    #[test]
    fn status_and_tool_icons_stand_out_on_their_chips() {
        for (theme, p) in THEMES {
            let colors = Status::ALL
                .iter()
                .map(|s| (format!("{s:?}"), p.status(*s)))
                .chain(
                    ToolGroup::ALL
                        .iter()
                        .map(|g| (format!("{g:?}"), p.tool(*g))),
                );
            for (name, color) in colors {
                for (bg_name, bg) in surfaces(&p) {
                    let ratio = contrast_ratio(color, p.chip(color, bg));
                    assert!(
                        ratio >= NON_TEXT,
                        "{theme} {name} icon on its chip over {bg_name} is {ratio:.2}:1"
                    );
                }
            }
        }
    }

    #[test]
    fn primary_label_reads_on_its_fill_and_the_fill_stands_out() {
        for (theme, p) in THEMES {
            for (state, fill) in [
                ("rest", p.primary),
                ("hover", p.primary_hover()),
                ("pressed", p.primary_pressed()),
            ] {
                let label = contrast_ratio(p.on_primary, fill);
                assert!(
                    label >= AA_TEXT,
                    "{theme} primary label {state} is {label:.2}:1"
                );
                assert_on_every_surface(&p, theme, &format!("primary {state}"), fill, NON_TEXT);
            }
        }
    }

    #[test]
    fn the_accent_is_ink_and_the_three_hues_are_the_status_colors() {
        for (theme, p) in THEMES {
            assert_eq!(p.accent, p.text, "{theme} accent");
            assert_eq!(p.status(Status::NeedsYou), p.signal, "{theme} signal");
            assert_eq!(p.status(Status::Error), p.danger, "{theme} danger");
            assert_eq!(p.status(Status::Done), p.success, "{theme} success");
        }
    }

    #[test]
    fn hover_and_selected_rows_step_away_from_the_background() {
        for (theme, p) in THEMES {
            let distance = |c: u32| (relative_luminance(c) - relative_luminance(p.bg)).abs();
            assert!(
                distance(p.active) > distance(p.hover) && distance(p.hover) > 0.0,
                "{theme} hover and active"
            );
            assert_ne!(
                p.hover, p.surface,
                "{theme} a hovered sidebar row must show"
            );
        }
    }

    #[test]
    fn a_selected_row_keeps_its_status_marks_and_muted_text() {
        for (theme, p) in THEMES {
            for s in Status::ALL {
                let ratio = contrast_ratio(p.status(s), p.active);
                assert!(
                    ratio >= NON_TEXT,
                    "{theme} {s:?} mark on active is {ratio:.2}:1"
                );
            }
            let muted = contrast_ratio(p.text_muted, p.active);
            assert!(muted >= AA_TEXT, "{theme} muted on active is {muted:.2}:1");
        }
    }

    #[test]
    fn the_composer_focus_border_stands_out() {
        for (theme, p) in THEMES {
            for (bg_name, bg) in [("surface", p.surface), ("elevated", p.elevated)] {
                let ratio = contrast_ratio(p.border_focus, bg);
                assert!(
                    ratio >= NON_TEXT,
                    "{theme} focus border on {bg_name} is {ratio:.2}:1"
                );
            }
        }
    }

    #[test]
    fn diff_lines_read_on_their_tints() {
        for (theme, p) in THEMES {
            for (tint_name, tint) in [("add", p.add), ("del", p.del)] {
                for (name, fg) in [("text", p.text), ("muted", p.text_muted)] {
                    let ratio = contrast_ratio(fg, tint);
                    assert!(
                        ratio >= AA_TEXT,
                        "{theme} {name} on {tint_name} is {ratio:.2}:1"
                    );
                }
            }
        }
    }

    #[test]
    fn an_unlit_cell_sits_near_the_background() {
        for (theme, p) in THEMES {
            let off = p.cell_off();
            assert!(
                contrast_ratio(off, p.bg) < contrast_ratio(off, p.text),
                "{theme} unlit cell {off:06X}"
            );
            assert_ne!(off, p.bg, "{theme} an unlit cell must still show");
        }
    }

    #[test]
    fn mark_lanes_step_down_from_the_outer_arc() {
        for (theme, p) in THEMES {
            for (bg_name, bg) in [("bg", p.bg), ("surface", p.surface)] {
                let [outer, middle, inner] =
                    [p.mark.outer, p.mark.middle, p.mark.inner].map(|c| contrast_ratio(c, bg));
                assert!(
                    outer > middle && middle > inner && inner >= NON_TEXT,
                    "{theme} mark on {bg_name}: {outer:.2} {middle:.2} {inner:.2}"
                );
                assert!(contrast_ratio(p.mark.core, bg) >= outer, "{theme} core");
            }
        }
    }

    #[test]
    fn themes_are_what_they_say() {
        assert!(DARK.is_dark() && !LIGHT.is_dark());
        assert_eq!(Palette::for_theme(Theme::Light), LIGHT);
        assert!(relative_luminance(DARK.bg) < relative_luminance(DARK.text));
        assert!(relative_luminance(LIGHT.bg) > relative_luminance(LIGHT.text));
    }

    #[test]
    fn tools_are_grouped_by_name() {
        let cases: &[(&str, ToolGroup)] = &[
            ("read", ToolGroup::Read),
            ("grep", ToolGroup::Read),
            ("Edit", ToolGroup::Edit),
            ("apply_patch", ToolGroup::Edit),
            ("bash", ToolGroup::Shell),
            ("eval", ToolGroup::Shell),
            ("web_fetch", ToolGroup::Web),
            ("mcp__tracker__create", ToolGroup::Mcp),
            ("task", ToolGroup::Agent),
            ("brand_new_tool", ToolGroup::Other),
            ("", ToolGroup::Other),
        ];
        for (tool, group) in cases {
            assert_eq!(ToolGroup::of(tool), *group, "{tool:?}");
        }
    }

    #[test]
    fn the_enum_lists_match_the_color_tables() {
        for (i, s) in Status::ALL.iter().enumerate() {
            assert_eq!(*s as usize, i, "{s:?}");
        }
        for (i, g) in ToolGroup::ALL.iter().enumerate() {
            assert_eq!(*g as usize, i, "{g:?}");
        }
    }
}
