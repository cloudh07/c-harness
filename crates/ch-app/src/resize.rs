//! The edges between the columns: the sidebar's right edge and the inspector's left are handles.
//! A drag moves one, an arrow key moves it 10 px, Home and End take it to the narrowest and the
//! widest the window allows, and a double-click puts its panel back to the default width. The
//! widths live in one app-wide place, so the shell and the session view read the same numbers,
//! and they are kept in their own file between runs. The rules themselves are in `frame`.

use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use ch_ui::{Palette, tokens};
use gpui_kit::base::{
    HandleEdge, InteractiveElementExt, ResizeHandleContext, ResizeHandleRenderer,
    ResizeHandleState, Spring, resize_handle, spring,
};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    App, AppContext, Axis, Context, DragMoveEvent, Empty, FocusHandle, Global, InteractiveElement,
    IntoElement, KeyDownEvent, MouseButton, Orientation, Render, Role, StatefulInteractiveElement,
    Styled, Window, div, px, rgb,
};

use crate::frame::{self, Grab, Nudge, Panel, Widths};
use crate::settings;

/// The line a handle draws at rest, hovered or dragged: the hairline between two columns.
const HAIRLINE: f32 = 1.0;
/// The line a handle draws while it has keyboard focus, in the accent like every focus ring.
const FOCUS_LINE: f32 = 2.0;
/// The doc moves a panel's width on the smooth spring.
const PANEL: Spring = Spring::new(Duration::from_millis(tokens::motion::SMOOTH.response_ms))
    .with_damping(tokens::motion::SMOOTH.damping);

/// The widths, whether the sidebar is folded to its rail, the drag in progress, and the file the
/// widths are kept in.
#[derive(Debug, Default)]
struct Columns {
    widths: Widths,
    /// What the file holds, so a release that changed nothing writes nothing.
    saved: Widths,
    rail: bool,
    grab: Option<Grab>,
    path: Option<PathBuf>,
}

impl Global for Columns {}

impl Columns {
    /// The columns as the last run left them. A file that does not parse leaves the defaults, and
    /// the error comes back for the caller to report.
    fn opened(path: Option<PathBuf>) -> (Self, Option<io::Error>) {
        let loaded = path.as_deref().map_or(Ok(Widths::default()), frame::load);
        let (widths, err) = match loaded {
            Ok(widths) => (widths, None),
            Err(err) => (Widths::default(), Some(err)),
        };
        let columns = Self {
            widths,
            saved: widths,
            rail: false,
            grab: None,
            path,
        };
        (columns, err)
    }

    /// Ends a drag, and writes the widths with `write` if they changed since the last write. A
    /// failed write leaves the mark where it was, so the next release tries again.
    fn persist(&mut self, write: impl FnOnce(&Path, Widths) -> io::Result<()>) -> io::Result<()> {
        self.grab = None;
        let Some(path) = self.path.as_deref() else {
            return Ok(());
        };
        if self.widths == self.saved {
            return Ok(());
        }
        write(path, self.widths)?;
        self.saved = self.widths;
        Ok(())
    }

    /// Starts a drag of `panel`'s edge with the pointer at `from_x`, the panel placed at `width`.
    /// A release outside the window may not reach the handle (not checked in GPUI), so a drag
    /// still open is ended and written first. The grab keeps the width the user chose, which a
    /// narrow window can show narrower than it is.
    fn grab(
        &mut self,
        panel: Panel,
        (from_x, width, limit): (f32, f32, f32),
        write: impl FnOnce(&Path, Widths) -> io::Result<()>,
    ) -> io::Result<()> {
        let written = self.persist(write);
        self.grab = Some(Grab {
            panel,
            from_x,
            from_width: width,
            chosen: self.widths.of(panel),
            limit,
        });
        written
    }

    /// Moves `panel`'s edge a key's worth from `width`, where it is placed. A key that cannot move
    /// the edge, against the window's cap, keeps the width the user chose.
    fn nudge(&mut self, panel: Panel, width: f32, nudge: Nudge, limit: f32) {
        let moved = frame::nudged(panel, width, nudge, limit);
        let kept = frame::kept(self.widths.of(panel), width, moved);
        self.widths = self.widths.with(panel, kept);
    }
}

/// Reads the widths the last run kept. Call once, before the first window opens.
pub fn init(cx: &mut App) {
    let path = settings::layout_path();
    if path.is_none() {
        eprintln!("c-harness: no config folder, so the panel widths are not kept between runs");
    }
    let (columns, err) = Columns::opened(path);
    if let Some(err) = err {
        eprintln!("c-harness: kept the default panel widths: {err}");
    }
    cx.set_global(columns);
    // A drag the app quits in the middle of has had no release to write it.
    cx.on_app_quit(|cx| {
        persist(cx);
        async {}
    })
    .detach();
}

/// The widths the user chose. Before `init`, as in the gallery, the defaults.
pub fn widths(cx: &App) -> Widths {
    cx.try_global::<Columns>()
        .map_or_else(Widths::default, |columns| columns.widths)
}

/// Whether the sidebar is folded to its rail.
pub fn rail(cx: &App) -> bool {
    cx.try_global::<Columns>()
        .is_some_and(|columns| columns.rail)
}

/// Folds the sidebar to its rail, or opens it again.
pub fn toggle_rail(cx: &mut App) {
    let columns = cx.default_global::<Columns>();
    columns.rail = !columns.rail;
}

/// Whether the pointer is dragging `panel`'s edge, so its width follows the pointer at once
/// instead of springing after it.
fn dragging(panel: Panel, cx: &App) -> bool {
    cx.has_active_drag()
        && cx
            .try_global::<Columns>()
            .and_then(|columns| columns.grab)
            .is_some_and(|grab| grab.panel == panel)
}

/// How wide the sidebar shows on its way to `target`: on the smooth spring, except while its edge
/// is dragged, when it stays under the pointer instead of trailing it.
pub fn sidebar_width(target: f32, window: &mut Window, cx: &mut App) -> f32 {
    let policy = PANEL.with_travel(!dragging(Panel::Sidebar, cx));
    spring(("sidebar", "width"), target, policy, window, cx)
}

/// How far open the inspector is, 0 shut and 1 open, on the same spring. Its width is that share
/// of the width it is placed at, so a drag or a resized window moves its edge at once and only
/// opening and shutting it travel.
pub fn inspector_open(open: bool, window: &mut Window, cx: &mut App) -> f32 {
    let target = if open { 1.0 } else { 0.0 };
    spring(("inspector", "open"), target, PANEL, window, cx)
}

/// The inspector's width at `open` of the way. A spring that overshoots never draws it wider than
/// its place, where the thread would show through beside it.
pub fn open_width(placed: f32, open: f32) -> f32 {
    placed * open.clamp(0.0, 1.0)
}

fn set_width(panel: Panel, width: f32, cx: &mut App) {
    let columns = cx.default_global::<Columns>();
    columns.widths = columns.widths.with(panel, width);
}

fn report(written: io::Result<()>) {
    if let Err(err) = written {
        eprintln!("c-harness: could not save the panel widths: {err}");
    }
}

fn persist(cx: &mut App) {
    report(cx.default_global::<Columns>().persist(frame::save));
}

/// What a drag carries. Which panel it moves is in the grab, set when the drag begins.
#[derive(Clone, Copy)]
struct Edge;

/// What a drag draws at the pointer: nothing, since the edge itself moves.
struct Dragged;

impl Render for Dragged {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

/// The handle on `panel`'s inner edge. `width` is the width the panel is placed at, not the one
/// its spring shows on the way there, so keys and drags start from where the edge is going.
/// `limit` is the most room the window leaves the panel. The handle goes inside the panel's
/// frame, which must be `relative`.
pub fn handle(
    panel: Panel,
    p: Palette,
    focus: &FocusHandle,
    width: f32,
    limit: f32,
    window: &Window,
) -> impl IntoElement + use<> {
    let keyboard = focus.is_focused(window) && window.last_input_was_keyboard();
    let (id, label, edge) = match panel {
        Panel::Sidebar => ("resize-sidebar", "Resize sidebar", HandleEdge::Trailing),
        Panel::Inspector => ("resize-inspector", "Resize inspector", HandleEdge::Leading),
    };
    resize_handle::<Edge, Dragged>(id, Axis::Horizontal)
        .inside(edge)
        .with_appearance(look(p, keyboard))
        .on_drag(Edge, move |_, _, window, cx| {
            let from_x = f32::from(window.mouse_position().x);
            let columns = cx.default_global::<Columns>();
            report(columns.grab(panel, (from_x, width, limit), frame::save));
            cx.new(|_| Dragged)
        })
        .on_drag_move::<Edge>(move |event, window, cx| follow(panel, event, window, cx))
        .on_mouse_up(MouseButton::Left, |_, _, cx| persist(cx))
        .on_mouse_up_out(MouseButton::Left, |_, _, cx| persist(cx))
        .on_double_click(move |_, window, cx| {
            let columns = cx.default_global::<Columns>();
            columns.widths = columns.widths.reset(panel);
            persist(cx);
            window.refresh();
        })
        .track_focus(focus)
        .on_key_down(move |event, window, cx| nudge(panel, width, limit, event, window, cx))
        .role(Role::Splitter)
        .aria_label(label)
        .aria_orientation(Orientation::Vertical)
        .aria_numeric_value(f64::from(width))
        .aria_min_numeric_value(f64::from(panel.min()))
        .aria_max_numeric_value(f64::from(panel.max().min(limit).max(panel.min())))
        .aria_numeric_value_step(f64::from(frame::STEP))
}

/// Moves the edge with the pointer while this panel's edge is the one grabbed.
fn follow(panel: Panel, event: &DragMoveEvent<Edge>, window: &mut Window, cx: &mut App) {
    let grab = cx
        .try_global::<Columns>()
        .and_then(|columns| columns.grab)
        .filter(|grab| grab.panel == panel);
    let Some(grab) = grab else {
        return;
    };
    set_width(panel, grab.width_at(f32::from(event.event.position.x)), cx);
    window.refresh();
}

/// An arrow, Home or End on the focused handle. Other keys, and any key held with a modifier, go
/// on to whatever else listens. Every press that changes a width writes the file, a held key's
/// repeats included: the file is a few bytes, and nothing is left unwritten if the app closes
/// with the key still down.
fn nudge(
    panel: Panel,
    width: f32,
    limit: f32,
    event: &KeyDownEvent,
    window: &mut Window,
    cx: &mut App,
) {
    let keys = &event.keystroke;
    if keys.modifiers.modified() {
        return;
    }
    let Some(nudge) = Nudge::from_key(&keys.key) else {
        return;
    };
    cx.default_global::<Columns>()
        .nudge(panel, width, nudge, limit);
    persist(cx);
    cx.stop_propagation();
    window.refresh();
}

/// The colour and thickness of a handle's line: the accent at 2 px under keyboard focus, the
/// focus grey while pressed or dragged, the strong line under the pointer, the plain one at rest.
/// The gallery draws its handle specimen from this too.
pub fn line(p: Palette, keyboard: bool, state: ResizeHandleState) -> (u32, f32) {
    if keyboard {
        return (p.accent, FOCUS_LINE);
    }
    let color = match state {
        ResizeHandleState::Idle => p.border,
        ResizeHandleState::Hovered => p.border_strong,
        ResizeHandleState::Pressed | ResizeHandleState::Dragging => p.border_focus,
    };
    (color, HAIRLINE)
}

fn look(p: Palette, keyboard: bool) -> ResizeHandleRenderer {
    Rc::new(
        move |handle: &ResizeHandleContext, _: &mut Window, _: &mut App| {
            let (color, thickness) = line(p, keyboard, handle.state());
            // A thicker line on the right edge grows inward, or the frame's clip cuts it.
            let inward = handle.edge() == Some(HandleEdge::Trailing) && thickness > HAIRLINE;
            Some(
                div()
                    .flex_none()
                    .h_full()
                    .w(px(thickness))
                    .when(inward, |line| line.ml(px(HAIRLINE - thickness)))
                    .bg(rgb(color))
                    .into_any_element(),
            )
        },
    )
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    fn kept_at(path: &Path) -> Columns {
        Columns::opened(Some(path.to_path_buf())).0
    }

    fn moved(columns: &mut Columns) {
        columns.widths = columns.widths.with(Panel::Sidebar, 300.0);
    }

    #[test]
    fn a_first_run_starts_at_the_default_widths_and_open() {
        let dir = tempfile::tempdir().unwrap();
        let (columns, err) = Columns::opened(Some(dir.path().join("layout.json")));
        assert!(err.is_none());
        assert_eq!(columns.widths, Widths::default());
        assert!(!columns.rail);
    }

    #[test]
    fn a_layout_file_that_does_not_parse_leaves_the_defaults_and_says_so() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("layout.json");
        std::fs::write(&path, "not json").unwrap();
        let (columns, err) = Columns::opened(Some(path));
        assert!(err.is_some());
        assert_eq!(columns.widths, Widths::default());
    }

    #[test]
    fn a_release_that_changed_nothing_writes_nothing_and_ends_the_drag() {
        let dir = tempfile::tempdir().unwrap();
        let mut columns = kept_at(&dir.path().join("layout.json"));
        columns.grab = Some(Grab {
            panel: Panel::Sidebar,
            from_x: 0.0,
            from_width: 248.0,
            chosen: 248.0,
            limit: 900.0,
        });
        let writes = Cell::new(0);
        columns
            .persist(|_, _| {
                writes.set(writes.get() + 1);
                Ok(())
            })
            .unwrap();
        assert_eq!(writes.get(), 0);
        assert!(columns.grab.is_none());
    }

    #[test]
    fn a_changed_width_is_written_once() {
        let dir = tempfile::tempdir().unwrap();
        let mut columns = kept_at(&dir.path().join("layout.json"));
        moved(&mut columns);
        let writes = Cell::new(0);
        for _ in 0..2 {
            columns
                .persist(|_, widths| {
                    assert_eq!(widths.sidebar, 300.0);
                    writes.set(writes.get() + 1);
                    Ok(())
                })
                .unwrap();
        }
        assert_eq!(writes.get(), 1);
    }

    #[test]
    fn a_failed_write_is_tried_again_on_the_next_release() {
        let dir = tempfile::tempdir().unwrap();
        let mut columns = kept_at(&dir.path().join("layout.json"));
        moved(&mut columns);
        assert!(
            columns
                .persist(|_, _| Err(io::Error::other("disk full")))
                .is_err()
        );
        let writes = Cell::new(0);
        columns
            .persist(|_, _| {
                writes.set(writes.get() + 1);
                Ok(())
            })
            .unwrap();
        assert_eq!(writes.get(), 1);
    }

    #[test]
    fn without_a_place_to_keep_them_the_widths_are_not_written() {
        let (mut columns, _) = Columns::opened(None);
        moved(&mut columns);
        let writes = Cell::new(0);
        columns
            .persist(|_, _| {
                writes.set(writes.get() + 1);
                Ok(())
            })
            .unwrap();
        assert_eq!(writes.get(), 0);
    }

    #[test]
    fn written_widths_come_back_on_the_next_run() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("layout.json");
        let mut columns = kept_at(&path);
        moved(&mut columns);
        columns.persist(frame::save).unwrap();
        assert_eq!(kept_at(&path).widths.sidebar, 300.0);
    }

    /// The inspector chosen at its widest, in a window that leaves it only 400 px.
    fn capped(path: &Path) -> Columns {
        let mut columns = kept_at(path);
        columns.widths = columns.widths.with(Panel::Inspector, 480.0);
        columns.saved = columns.widths;
        columns
    }

    #[test]
    fn a_key_against_the_window_cap_keeps_the_wider_width() {
        let dir = tempfile::tempdir().unwrap();
        let mut columns = capped(&dir.path().join("layout.json"));
        columns.nudge(Panel::Inspector, 400.0, Nudge::End, 400.0);
        assert_eq!(columns.widths.inspector, 480.0);
    }

    #[test]
    fn a_key_that_moves_the_edge_keeps_where_it_went() {
        let dir = tempfile::tempdir().unwrap();
        let mut columns = capped(&dir.path().join("layout.json"));
        columns.nudge(Panel::Inspector, 400.0, Nudge::Right, 400.0);
        assert_eq!(columns.widths.inspector, 400.0 - frame::STEP);
    }

    #[test]
    fn a_grab_writes_the_open_drag_and_keeps_the_chosen_width() {
        let dir = tempfile::tempdir().unwrap();
        let mut columns = capped(&dir.path().join("layout.json"));
        columns.widths = columns.widths.with(Panel::Sidebar, 300.0);
        let writes = Cell::new(0);
        columns
            .grab(Panel::Inspector, (900.0, 400.0, 400.0), |_, widths| {
                assert_eq!(widths.sidebar, 300.0);
                writes.set(writes.get() + 1);
                Ok(())
            })
            .unwrap();
        assert_eq!(writes.get(), 1, "the drag left open is written first");
        assert_eq!(
            columns.grab,
            Some(Grab {
                panel: Panel::Inspector,
                from_x: 900.0,
                from_width: 400.0,
                chosen: 480.0,
                limit: 400.0,
            })
        );
    }

    #[test]
    fn a_grab_starts_even_when_the_open_drag_could_not_be_written() {
        let dir = tempfile::tempdir().unwrap();
        let mut columns = capped(&dir.path().join("layout.json"));
        columns.widths = columns.widths.with(Panel::Sidebar, 300.0);
        let grabbed = columns.grab(Panel::Sidebar, (10.0, 300.0, 360.0), |_, _| {
            Err(io::Error::other("disk full"))
        });
        assert!(grabbed.is_err());
        assert!(
            columns
                .grab
                .is_some_and(|grab| grab.panel == Panel::Sidebar)
        );
    }

    #[test]
    fn keyboard_focus_draws_the_accent_at_two_pixels() {
        let p = ch_ui::DARK;
        for state in [ResizeHandleState::Idle, ResizeHandleState::Dragging] {
            assert_eq!(line(p, true, state), (p.accent, FOCUS_LINE));
        }
    }

    #[test]
    fn the_line_firms_up_under_the_pointer_and_while_dragged() {
        let p = ch_ui::LIGHT;
        assert_eq!(
            line(p, false, ResizeHandleState::Idle),
            (p.border, HAIRLINE)
        );
        assert_eq!(
            line(p, false, ResizeHandleState::Hovered),
            (p.border_strong, HAIRLINE)
        );
        for state in [ResizeHandleState::Pressed, ResizeHandleState::Dragging] {
            assert_eq!(line(p, false, state), (p.border_focus, HAIRLINE));
        }
    }

    #[test]
    fn the_inspector_opens_in_proportion_and_never_past_its_place() {
        assert_eq!(open_width(340.0, 0.0), 0.0);
        assert_eq!(open_width(340.0, 0.5), 170.0);
        assert_eq!(open_width(340.0, 1.0), 340.0);
        assert_eq!(
            open_width(340.0, 1.08),
            340.0,
            "an overshoot stays at the place"
        );
        assert_eq!(open_width(340.0, -0.05), 0.0, "an undershoot stays shut");
    }
}
