//! The window's three columns: the sidebar, the thread and the inspector. How wide each may be,
//! what a drag or a key does to that, where the inspector goes when the window is narrow, and the
//! file that keeps the chosen widths between runs. Nothing here touches GPUI, so the rules are
//! tested on their own; `resize` puts them on screen.

use std::fs;
use std::io;
use std::path::Path;

use ch_ui::tokens::layout;
use serde::{Deserialize, Serialize};

/// How far one arrow key moves a handle.
pub const STEP: f32 = 10.0;

/// A column with a handle the user can drag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    Sidebar,
    Inspector,
}

impl Panel {
    pub fn min(self) -> f32 {
        match self {
            Self::Sidebar => layout::SIDEBAR_MIN,
            Self::Inspector => layout::INSPECTOR_MIN,
        }
    }

    pub fn max(self) -> f32 {
        match self {
            Self::Sidebar => layout::SIDEBAR_MAX,
            Self::Inspector => layout::INSPECTOR_MAX,
        }
    }

    pub fn default_width(self) -> f32 {
        match self {
            Self::Sidebar => layout::SIDEBAR,
            Self::Inspector => layout::INSPECTOR,
        }
    }

    /// The sidebar's handle is its right edge, so moving it right widens the panel. The
    /// inspector's is its left edge, so moving it left does.
    fn grows_rightward(self) -> bool {
        matches!(self, Self::Sidebar)
    }

    /// The width kept within this panel's range and no wider than `limit`, the room the window
    /// leaves it. The minimum wins over a limit below it. A NaN is the default width.
    pub fn clamp(self, width: f32, limit: f32) -> f32 {
        let widest = self.max().min(limit).max(self.min());
        let width = if width.is_nan() {
            self.default_width()
        } else {
            width
        };
        width.clamp(self.min(), widest)
    }
}

/// The widths the user chose for the two side panels. What the window shows can be narrower: the
/// rail stands in for the sidebar, and a narrow window caps the inspector.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Widths {
    pub sidebar: f32,
    pub inspector: f32,
}

impl Default for Widths {
    fn default() -> Self {
        Self {
            sidebar: layout::SIDEBAR,
            inspector: layout::INSPECTOR,
        }
    }
}

impl Widths {
    /// These widths with `panel` set to `width`, kept in its range.
    pub fn with(self, panel: Panel, width: f32) -> Self {
        let width = panel.clamp(width, f32::INFINITY);
        match panel {
            Panel::Sidebar => Self {
                sidebar: width,
                ..self
            },
            Panel::Inspector => Self {
                inspector: width,
                ..self
            },
        }
    }

    /// The width chosen for `panel`.
    pub fn of(self, panel: Panel) -> f32 {
        match panel {
            Panel::Sidebar => self.sidebar,
            Panel::Inspector => self.inspector,
        }
    }

    /// These widths with `panel` back at its default, which a double-click on its handle asks for.
    pub fn reset(self, panel: Panel) -> Self {
        self.with(panel, panel.default_width())
    }

    /// Each width kept in its range, for a file edited by hand.
    fn clamped(self) -> Self {
        self.with(Panel::Sidebar, self.sidebar)
            .with(Panel::Inspector, self.inspector)
    }
}

/// What a key on a focused handle asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nudge {
    Left,
    Right,
    Home,
    End,
}

impl Nudge {
    /// GPUI's name for the key, as `KeyDownEvent` gives it.
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "left" => Some(Self::Left),
            "right" => Some(Self::Right),
            "home" => Some(Self::Home),
            "end" => Some(Self::End),
            _ => None,
        }
    }
}

/// The width a key moves `panel` to from the width it shows. An arrow moves the handle a step the
/// way it points, so the same key widens the sidebar and narrows the inspector. Home and End go to
/// the narrowest and the widest the window allows.
pub fn nudged(panel: Panel, shown: f32, nudge: Nudge, limit: f32) -> f32 {
    let step = |rightward: bool| {
        if rightward == panel.grows_rightward() {
            STEP
        } else {
            -STEP
        }
    };
    let width = match nudge {
        Nudge::Left => shown + step(false),
        Nudge::Right => shown + step(true),
        Nudge::Home => panel.min(),
        Nudge::End => panel.max(),
    };
    panel.clamp(width, limit)
}

/// Closer than a hundredth of a pixel, two edge positions are taken as the same.
const SAME_EDGE: f32 = 0.01;

/// The width to keep once a drag or a key has taken `panel`'s edge from `shown` to `moved`. A
/// narrow window can show a panel narrower than `chosen`; a move that leaves the edge where it
/// showed keeps that choice, so pushing against the window's cap never forgets the wider width.
pub fn kept(chosen: f32, shown: f32, moved: f32) -> f32 {
    if (moved - shown).abs() < SAME_EDGE {
        chosen
    } else {
        moved
    }
}

/// A drag in progress: where the pointer was when it began, how wide the panel showed then and
/// was chosen to be, and the most room the window leaves it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grab {
    pub panel: Panel,
    pub from_x: f32,
    pub from_width: f32,
    pub chosen: f32,
    pub limit: f32,
}

impl Grab {
    /// The width to keep with the pointer at `x`. It follows the pointer's travel from where the
    /// drag began, so the few pixels a press must move before it counts as a drag never make the
    /// edge jump to the pointer, and an edge that ends where it showed keeps the chosen width.
    pub fn width_at(self, x: f32) -> f32 {
        let travel = x - self.from_x;
        let grown = if self.panel.grows_rightward() {
            travel
        } else {
            -travel
        };
        let moved = self.panel.clamp(self.from_width + grown, self.limit);
        kept(self.chosen, self.from_width, moved)
    }
}

/// How wide the sidebar shows: the rail when folded, else the chosen width.
pub fn sidebar_shown(widths: Widths, rail: bool) -> f32 {
    if rail {
        layout::RAIL
    } else {
        Panel::Sidebar.clamp(widths.sidebar, f32::INFINITY)
    }
}

/// Where the inspector goes and how wide it shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    /// Over the thread's right side, with a shadow, instead of a column beside it.
    pub floating: bool,
    pub width: f32,
    /// The widest the window lets it be where it is.
    pub limit: f32,
}

/// Docked beside the thread while the window is at least 1100 wide and the thread keeps its
/// minimum; floating over the thread otherwise. Docked, the inspector narrows before the thread
/// does.
pub fn placement(window: f32, sidebar: f32, chosen: f32) -> Placement {
    let room = window - sidebar - layout::THREAD_MIN;
    let floating = window < layout::INSPECTOR_OVERLAY_BELOW || room < layout::INSPECTOR_MIN;
    // Floating, it covers the thread at most, never the sidebar.
    let limit = if floating { window - sidebar } else { room };
    Placement {
        floating,
        width: Panel::Inspector.clamp(chosen, limit),
        limit,
    }
}

/// The widths kept from the last run. A first run has no file and gets the defaults; a file that
/// does not parse is an error for the caller to report. A width edited out of range is brought
/// back into it.
pub fn load(path: &Path) -> io::Result<Widths> {
    match fs::read_to_string(path) {
        Ok(text) => serde_json::from_str::<Widths>(&text)
            .map(Widths::clamped)
            .map_err(io::Error::other),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(Widths::default()),
        Err(err) => Err(err),
    }
}

pub fn save(path: &Path, widths: Widths) -> io::Result<()> {
    crate::settings::write_json(path, &widths)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOMY: f32 = f32::INFINITY;

    #[test]
    fn at_1366_with_both_panels_at_default_the_thread_keeps_778() {
        let sidebar = sidebar_shown(Widths::default(), false);
        let inspector = placement(1366.0, sidebar, layout::INSPECTOR);
        assert!(!inspector.floating);
        assert_eq!(1366.0 - sidebar - inspector.width, 778.0);
    }

    #[test]
    fn the_inspector_floats_below_1100_and_docks_from_1100() {
        assert!(placement(1099.0, layout::SIDEBAR, layout::INSPECTOR).floating);
        let docked = placement(1100.0, layout::SIDEBAR, layout::INSPECTOR);
        assert!(!docked.floating);
        assert_eq!(docked.width, layout::INSPECTOR);
    }

    #[test]
    fn docked_the_inspector_gives_way_before_the_thread_does() {
        let docked = placement(1200.0, layout::SIDEBAR_MAX, layout::INSPECTOR_MAX);
        assert!(!docked.floating);
        assert_eq!(docked.width, 360.0);
        assert_eq!(docked.limit, 360.0);
        assert_eq!(
            1200.0 - layout::SIDEBAR_MAX - docked.width,
            layout::THREAD_MIN
        );
    }

    #[test]
    fn the_inspector_floats_when_docking_would_squeeze_the_thread() {
        // 1110 - 360 - 480 leaves 270, under the inspector's 280.
        let floating = placement(1110.0, layout::SIDEBAR_MAX, layout::INSPECTOR);
        assert!(floating.floating);
        assert_eq!(floating.width, layout::INSPECTOR);
        assert_eq!(floating.limit, 1110.0 - layout::SIDEBAR_MAX);
    }

    #[test]
    fn widths_stay_in_each_panels_range() {
        let widths = Widths::default();
        assert_eq!(
            widths.with(Panel::Sidebar, 10.0).sidebar,
            layout::SIDEBAR_MIN
        );
        assert_eq!(
            widths.with(Panel::Sidebar, 999.0).sidebar,
            layout::SIDEBAR_MAX
        );
        assert_eq!(
            widths.with(Panel::Inspector, 100.0).inspector,
            layout::INSPECTOR_MIN
        );
        assert_eq!(
            widths.with(Panel::Inspector, 900.0).inspector,
            layout::INSPECTOR_MAX
        );
        assert_eq!(
            widths.with(Panel::Sidebar, f32::NAN).sidebar,
            layout::SIDEBAR
        );
        assert_eq!(widths.with(Panel::Sidebar, 300.0).sidebar, 300.0);
        assert_eq!(widths.with(Panel::Sidebar, 300.0).inspector, 340.0);
    }

    #[test]
    fn the_folded_sidebar_is_the_docs_48_px_rail() {
        assert_eq!(sidebar_shown(Widths::default(), false), 248.0);
        assert_eq!(sidebar_shown(Widths::default(), true), 48.0);
        let wide = Widths::default().with(Panel::Sidebar, 300.0);
        assert_eq!(sidebar_shown(wide, false), 300.0);
        assert_eq!(sidebar_shown(wide, true), 48.0);
    }

    #[test]
    fn arrow_keys_move_the_handle_the_way_they_point() {
        assert_eq!(nudged(Panel::Sidebar, 248.0, Nudge::Right, ROOMY), 258.0);
        assert_eq!(nudged(Panel::Sidebar, 248.0, Nudge::Left, ROOMY), 238.0);
        // The inspector's handle is its left edge: moving it left widens the panel.
        assert_eq!(nudged(Panel::Inspector, 340.0, Nudge::Left, ROOMY), 350.0);
        assert_eq!(nudged(Panel::Inspector, 340.0, Nudge::Right, ROOMY), 330.0);
    }

    #[test]
    fn home_and_end_jump_to_the_narrowest_and_the_widest_the_window_allows() {
        assert_eq!(nudged(Panel::Sidebar, 248.0, Nudge::Home, ROOMY), 200.0);
        assert_eq!(nudged(Panel::Sidebar, 248.0, Nudge::End, ROOMY), 360.0);
        assert_eq!(nudged(Panel::Inspector, 340.0, Nudge::Home, ROOMY), 280.0);
        assert_eq!(nudged(Panel::Inspector, 340.0, Nudge::End, ROOMY), 480.0);
        assert_eq!(nudged(Panel::Inspector, 340.0, Nudge::End, 360.0), 360.0);
    }

    #[test]
    fn keys_stop_at_the_ends() {
        assert_eq!(nudged(Panel::Sidebar, 360.0, Nudge::Right, ROOMY), 360.0);
        assert_eq!(nudged(Panel::Sidebar, 200.0, Nudge::Left, ROOMY), 200.0);
        assert_eq!(nudged(Panel::Inspector, 355.0, Nudge::Left, 360.0), 360.0);
    }

    #[test]
    fn only_the_four_handle_keys_are_read() {
        assert_eq!(Nudge::from_key("left"), Some(Nudge::Left));
        assert_eq!(Nudge::from_key("right"), Some(Nudge::Right));
        assert_eq!(Nudge::from_key("home"), Some(Nudge::Home));
        assert_eq!(Nudge::from_key("end"), Some(Nudge::End));
        assert_eq!(Nudge::from_key("up"), None);
        assert_eq!(Nudge::from_key("enter"), None);
    }

    #[test]
    fn a_double_click_puts_one_panel_back_to_its_default() {
        let chosen = Widths {
            sidebar: 300.0,
            inspector: 400.0,
        };
        let reset = chosen.reset(Panel::Sidebar);
        assert_eq!(reset.sidebar, layout::SIDEBAR);
        assert_eq!(reset.inspector, 400.0);
        assert_eq!(chosen.reset(Panel::Inspector).inspector, layout::INSPECTOR);
    }

    #[test]
    fn a_drag_follows_the_pointers_travel_from_where_it_began() {
        let grab = Grab {
            panel: Panel::Sidebar,
            from_x: 250.0,
            from_width: 248.0,
            chosen: 248.0,
            limit: ROOMY,
        };
        assert_eq!(grab.width_at(250.0), 248.0, "no travel, no jump");
        assert_eq!(grab.width_at(302.0), 300.0);
        assert_eq!(grab.width_at(1000.0), 360.0);
        assert_eq!(grab.width_at(0.0), 200.0);
    }

    #[test]
    fn dragging_the_inspectors_edge_left_widens_it_up_to_the_room_left() {
        let grab = Grab {
            panel: Panel::Inspector,
            from_x: 1000.0,
            from_width: 340.0,
            chosen: 340.0,
            limit: 400.0,
        };
        assert_eq!(grab.width_at(950.0), 390.0);
        assert_eq!(grab.width_at(900.0), 400.0);
        assert_eq!(grab.width_at(1100.0), 280.0);
    }

    #[test]
    fn an_edge_left_where_it_showed_keeps_the_chosen_width() {
        assert_eq!(kept(480.0, 360.0, 360.0), 480.0);
        assert_eq!(kept(480.0, 360.0, 360.001), 480.0);
        assert_eq!(kept(480.0, 360.0, 350.0), 350.0);
        assert_eq!(kept(300.0, 300.0, 310.0), 310.0);
    }

    #[test]
    fn each_panel_reads_its_own_width() {
        let widths = Widths {
            sidebar: 300.0,
            inspector: 400.0,
        };
        assert_eq!(widths.of(Panel::Sidebar), 300.0);
        assert_eq!(widths.of(Panel::Inspector), 400.0);
    }

    /// A 1200 px window caps the inspector at 360 while the person chose 480.
    #[test]
    fn dragging_against_the_windows_cap_keeps_the_wider_choice() {
        let grab = Grab {
            panel: Panel::Inspector,
            from_x: 840.0,
            from_width: 360.0,
            chosen: 480.0,
            limit: 360.0,
        };
        assert_eq!(grab.width_at(840.0), 480.0, "a press with no travel");
        assert_eq!(grab.width_at(700.0), 480.0, "pushed wider than the cap");
        assert_eq!(grab.width_at(850.0), 350.0, "narrowed: a new choice");
    }

    #[test]
    fn a_key_against_the_windows_cap_keeps_the_wider_choice() {
        let shown = 360.0;
        for nudge in [Nudge::Left, Nudge::End] {
            let moved = nudged(Panel::Inspector, shown, nudge, 360.0);
            assert_eq!(kept(480.0, shown, moved), 480.0, "{nudge:?}");
        }
        let moved = nudged(Panel::Inspector, shown, Nudge::Right, 360.0);
        assert_eq!(kept(480.0, shown, moved), 350.0);
    }

    #[test]
    fn chosen_widths_survive_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("c-harness").join("layout.json");
        let chosen = Widths {
            sidebar: 300.0,
            inspector: 400.0,
        };
        save(&path, chosen).unwrap();
        assert_eq!(load(&path).unwrap(), chosen);
    }

    #[test]
    fn a_first_run_has_the_default_widths() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            load(&dir.path().join("layout.json")).unwrap(),
            Widths::default()
        );
    }

    #[test]
    fn a_layout_file_that_does_not_parse_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("layout.json");
        fs::write(&path, "not json").unwrap();
        assert!(load(&path).is_err());
    }

    #[test]
    fn a_width_edited_out_of_range_is_brought_back() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("layout.json");
        fs::write(&path, r#"{"sidebar": 5000}"#).unwrap();
        let widths = load(&path).unwrap();
        assert_eq!(widths.sidebar, layout::SIDEBAR_MAX);
        assert_eq!(
            widths.inspector,
            layout::INSPECTOR,
            "a missing width is the default"
        );
    }
}
