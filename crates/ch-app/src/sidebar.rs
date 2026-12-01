//! The sidebar as the board draws it (§5.1): the app's name and the button that folds it, a new
//! session, the sessions grouped by what they ask of the person, and Settings at the foot.
//! Folded, on that button or Mod+B, it is the doc's 48 px rail: the same parts as an icon or a
//! mark each, with their words under the pointer. Open, its edge is a handle that drags, takes
//! the arrow keys, and goes back to the default width on a double-click; the width moves on the
//! smooth spring.

use ch_ui::tokens::{self, height, layout, radius, space};
use ch_ui::{Palette, Status};
use gpui_kit::base::Button;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    App, ClickEvent, Context, Div, ElementId, FocusHandle, InteractiveElement, IntoElement,
    ParentElement, RenderOnce, StatefulInteractiveElement, Styled, Window, div, px, rgb,
};

use crate::assets::{Icon, icon};
use crate::frame::{self, Panel};
use crate::parts::{kbd, rail_skeleton, skeleton};
use crate::session_row::{FOLDED_LEFT, SessionList, SessionRow, focus_inset};
use crate::view_model::{Group, SidebarRow, grouped};
use crate::widgets::{Tone, icon_text_button, on_ground, quiet_icon_button, tip};
use crate::{Screen, Shell, brand, driver, resize};

/// How the shortcut hints name the key held with a letter.
const MODIFIER: &str = if cfg!(target_os = "macos") {
    "⌘"
} else {
    "Ctrl"
};
/// The board pads the header 12 on the left and 8 on the right, and the rest of the sidebar 8.
const HEADER_LEFT: f32 = 12.0;
const EDGE: f32 = 8.0;
/// Space above and below the New session button.
const NEW_PAD_Y: f32 = 4.0;
/// Shown on a row that waits for the open session to end before it can resume.
const RESUME_LATER: &str = "Resume it once this session ends.";
/// The dot on the rail's Settings button while setup is unfinished, and its inset from the
/// button's top right corner.
const SETUP_DOT: f32 = 6.0;
const SETUP_DOT_INSET: f32 = 6.0;
/// The border the sidebar draws on its right edge.
const HAIRLINE: f32 = 1.0;

/// A shortcut as the hints print it: the modifier, then the key.
fn shortcut(key: &str) -> String {
    format!("{MODIFIER} {key}")
}

/// A hint with its shortcut after a middle dot, for a button that has no room to print the key.
fn with_key(hint: &str, key: &str) -> String {
    format!("{hint} · {}", shortcut(key))
}

/// What New session does from here, said under the pointer.
fn new_session_hint(live: bool, can_start: bool) -> &'static str {
    match (live, can_start) {
        (false, _) => "Start a session",
        (true, true) => {
            "End this session and start another. Work that has not landed stays in its worktree."
        }
        (true, false) => "Stop the agent before starting another session.",
    }
}

/// New session's tooltip in the rail, which names the button and its key since neither shows.
fn rail_new_session_tip(live: bool, can_start: bool) -> String {
    let head = with_key("New session", "N");
    if live {
        format!("{head}. {}", new_session_hint(live, can_start))
    } else {
        head
    }
}

/// What the sidebar's own button does from where the sidebar stands.
fn toggle_hint(rail: bool) -> &'static str {
    if rail {
        "Expand sidebar"
    } else {
        "Collapse sidebar"
    }
}

/// Settings' tooltip in the rail, where the words "Finish setup" have no room.
fn settings_hint(needs_setup: bool) -> String {
    let hint = if needs_setup {
        "Settings. Finish setup there"
    } else {
        "Settings"
    };
    with_key(hint, ",")
}

/// How far in from the rail's left edge a square `side` wide stands so it centres in the rail.
fn rail_inset(side: f32) -> f32 {
    (layout::RAIL - side) / 2.0
}

/// Which row is selected, counted across the groups: the open session's, while its screen shows.
fn selected_row(groups: &[(Group, Vec<SidebarRow>)], on_session: bool) -> Option<usize> {
    on_session
        .then(|| {
            groups
                .iter()
                .flat_map(|(_, rows)| rows)
                .position(|row| row.open)
        })
        .flatten()
}

/// A button at the sidebar's foot: the flat fill of the screen it opens while that screen
/// shows, a hover fill otherwise, and the focus ring inside its edge.
fn nav_button(p: Palette, id: &'static str, label: &'static str, active: bool) -> Button {
    let style = tokens::text::ROW;
    Button::new(id)
        .accessibility_label(label)
        .h(px(height::NAV_ROW))
        .items_center()
        .rounded(px(radius::CONTROL))
        .text_size(px(style.size))
        .line_height(px(style.line))
        .text_color(rgb(p.text))
        .cursor_pointer()
        .when(active, |row| row.bg(rgb(p.active)))
        .when(!active, |row| row.hover(move |s| s.bg(rgb(p.hover))))
        .focus_visible(move |s| s.shadow(focus_inset(p)))
}

/// The sidebar's frame. Its width springs to `width`, and its content is laid out at that width
/// from the first frame and clipped while the edge moves, so nothing inside reflows on the way.
/// Open, its edge is a handle that drags; the rail's edge is a plain line.
#[derive(IntoElement)]
struct Frame {
    palette: Palette,
    width: f32,
    /// The handle's focus, when the sidebar is open.
    edge: Option<FocusHandle>,
    content: Div,
}

impl RenderOnce for Frame {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = self.palette;
        let shown = resize::sidebar_width(self.width, window, cx);
        let limit = f32::from(window.viewport_size().width) - layout::THREAD_MIN;
        let handle = self
            .edge
            .map(|focus| resize::handle(Panel::Sidebar, p, &focus, self.width, limit, window));
        div()
            .relative()
            .flex()
            .flex_none()
            .h_full()
            .w(px(shown))
            .overflow_hidden()
            .bg(rgb(p.surface))
            .when(handle.is_none(), |frame| {
                frame.border_r_1().border_color(rgb(p.border))
            })
            .child(
                self.content
                    .flex()
                    .flex_col()
                    .flex_none()
                    .h_full()
                    .w(px(self.width - HAIRLINE)),
            )
            .children(handle)
    }
}

impl Shell {
    pub(crate) fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let rail = resize::rail(cx);
        let content = if rail {
            self.rail_content(cx)
        } else {
            self.full_content(cx)
        };
        Frame {
            palette: self.palette,
            width: frame::sidebar_shown(resize::widths(cx), rail),
            edge: (!rail).then(|| self.sidebar_edge.clone()),
            content,
        }
    }

    /// Mod+B and the sidebar's own button: folds the sidebar to its rail, or opens it again.
    pub(crate) fn toggle_sidebar(cx: &mut Context<Self>) {
        resize::toggle_rail(cx);
        cx.notify();
    }

    fn full_content(&self, cx: &mut Context<Self>) -> Div {
        let p = self.palette;
        div()
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(EDGE))
                    .h(px(height::BAR))
                    .pl(px(HEADER_LEFT))
                    .pr(px(EDGE))
                    .child(div().flex_1().min_w_0().child(brand::lockup(p)))
                    .child(self.toggle_button(cx)),
            )
            .child(self.new_session_button(cx))
            .child(self.session_list(false, cx))
            .child(self.settings_row(cx))
    }

    /// The rail: the sidebar's button where the name was, then New session, the sessions'
    /// marks and Settings, each centred in the 48 px.
    fn rail_content(&self, cx: &mut Context<Self>) -> Div {
        div()
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .h(px(height::BAR))
                    .pl(px(rail_inset(tokens::button::SMALL.height)))
                    .child(self.toggle_button(cx)),
            )
            .child(self.rail_new_session(cx))
            .child(self.session_list(true, cx))
            .child(self.rail_settings(cx))
    }

    fn toggle_button(&self, cx: &mut Context<Self>) -> Button {
        let p = self.palette;
        let hint = toggle_hint(resize::rail(cx));
        let button = quiet_icon_button(
            p,
            "toggle-sidebar",
            Icon::PanelLeft,
            hint,
            Tone::Ghost,
            tokens::button::SMALL,
            true,
        )
        .tooltip(tip(p, with_key(hint, "B")))
        .on_click(cx.listener(|_, _: &ClickEvent, _, cx| Shell::toggle_sidebar(cx)));
        on_ground(button, p, p.surface)
    }

    /// Whether a session can start now, and whether one is open.
    fn start_state(&self, cx: &mut Context<Self>) -> (bool, bool) {
        let session = self.session.read(cx);
        (session.can_start_new(), session.state().is_some())
    }

    fn new_session_button(&self, cx: &mut Context<Self>) -> Div {
        let p = self.palette;
        let (can_start, live) = self.start_state(cx);
        let button = icon_text_button(
            p,
            "new-session",
            Icon::Plus,
            "New session",
            Tone::Plain,
            can_start,
        )
        .w_full()
        .h(px(tokens::button::LARGE.height))
        .justify_start()
        .child(div().ml_auto().child(kbd(p, shortcut("N"))))
        .tooltip(tip(p, new_session_hint(live, can_start)))
        .on_click(cx.listener(|shell, _: &ClickEvent, window, cx| {
            shell.new_session(window, cx);
        }));
        div()
            .flex_none()
            .pt(px(NEW_PAD_Y))
            .px(px(EDGE))
            .pb(px(NEW_PAD_Y))
            .child(on_ground(button, p, p.surface))
    }

    fn rail_new_session(&self, cx: &mut Context<Self>) -> Div {
        let p = self.palette;
        let (can_start, live) = self.start_state(cx);
        let size = tokens::button::LARGE;
        let button = quiet_icon_button(
            p,
            "new-session",
            Icon::Plus,
            "New session",
            Tone::Plain,
            size,
            can_start,
        )
        .tooltip(tip(p, rail_new_session_tip(live, can_start)))
        .on_click(cx.listener(|shell, _: &ClickEvent, window, cx| {
            shell.new_session(window, cx);
        }));
        div()
            .flex_none()
            .py(px(NEW_PAD_Y))
            .pl(px(rail_inset(size.height)))
            .child(on_ground(button, p, p.surface))
    }

    /// The sessions under their groups, or in the rail their marks between hairlines. While the
    /// folder is still being searched for sessions an earlier run left, a skeleton stands below
    /// what is already known.
    fn session_list(&self, folded: bool, cx: &mut Context<Self>) -> Div {
        let p = self.palette;
        let (rows, scanning, live) = {
            let session = self.session.read(cx);
            (
                session.sidebar_rows(driver::epoch_ms() / 1_000),
                session.is_scanning(),
                session.state().is_some(),
            )
        };
        let reduce_motion = cx.reduce_motion();
        let groups = grouped(rows);
        let selected = selected_row(&groups, self.screen == Screen::Session);
        let mut list = SessionList::new("session-list", p, selected);
        for (group, rows) in groups {
            list = list.group(group.label(), rows.len());
            for row in rows {
                let waits = live && !row.open;
                list = list.row(
                    SessionRow::new(
                        ElementId::Name(format!("row-{}", row.key).into()),
                        p,
                        row.state,
                        row.title,
                        reduce_motion,
                    )
                    .subtitle(row.subtitle)
                    .when_some(row.meta, SessionRow::meta)
                    .when(waits, |r| r.tooltip(RESUME_LATER))
                    .on_click(cx.listener(|shell, _: &ClickEvent, _, cx| {
                        shell.show(Screen::Session, cx);
                    })),
                );
            }
        }
        let column = div().flex().flex_col().flex_1().min_h_0().overflow_hidden();
        if folded {
            column.pl(px(rail_inset(height::NAV_ROW))).child(
                div()
                    .flex()
                    .flex_col()
                    .w(px(height::NAV_ROW))
                    .child(list.folded())
                    .when(scanning, |rows| rows.child(rail_skeleton(p, FOLDED_LEFT))),
            )
        } else {
            column
                .px(px(EDGE))
                .child(list)
                .when(scanning, |rows| rows.child(skeleton(p)))
        }
    }

    fn settings_row(&self, cx: &mut Context<Self>) -> Div {
        let p = self.palette;
        let needs_setup = self.session.read(cx).needs_setup();
        let caption = tokens::text::CAPTION;
        let row = nav_button(
            p,
            "nav-settings",
            "Settings",
            self.screen == Screen::Settings,
        )
        .w_full()
        .justify_start()
        .gap(px(EDGE))
        .px(px(space::ROW_PADDING_X))
        .on_click(cx.listener(|shell, _: &ClickEvent, _, cx| {
            shell.show(Screen::Settings, cx);
        }))
        .child(icon(Icon::Settings, px(height::ICON), p.text_muted))
        .child(div().flex_1().child("Settings"))
        .when(needs_setup, |row| {
            row.child(
                div()
                    .text_size(px(caption.size))
                    .line_height(px(caption.line))
                    .text_color(rgb(p.status(Status::NeedsYou)))
                    .child("Finish setup"),
            )
        })
        .child(kbd(p, shortcut(",")));
        div().flex_none().p(px(EDGE)).child(row)
    }

    /// Settings in the rail: the gear alone, with a dot in the colour of a session that needs
    /// the person while setup is unfinished.
    fn rail_settings(&self, cx: &mut Context<Self>) -> Div {
        let p = self.palette;
        let needs_setup = self.session.read(cx).needs_setup();
        let row = nav_button(
            p,
            "nav-settings",
            "Settings",
            self.screen == Screen::Settings,
        )
        .w(px(height::NAV_ROW))
        .justify_center()
        .relative()
        .tooltip(tip(p, settings_hint(needs_setup)))
        .on_click(cx.listener(|shell, _: &ClickEvent, _, cx| {
            shell.show(Screen::Settings, cx);
        }))
        .child(icon(Icon::Settings, px(height::ICON), p.text_muted))
        .when(needs_setup, |row| {
            row.child(
                div()
                    .absolute()
                    .top(px(SETUP_DOT_INSET))
                    .right(px(SETUP_DOT_INSET))
                    .size(px(SETUP_DOT))
                    .rounded_full()
                    .bg(rgb(p.status(Status::NeedsYou))),
            )
        });
        div()
            .flex_none()
            .py(px(EDGE))
            .pl(px(rail_inset(height::NAV_ROW)))
            .child(row)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ch_core::SessionState;

    fn row(key: &str, open: bool) -> SidebarRow {
        SidebarRow {
            key: key.to_string(),
            state: SessionState::NeedsYou,
            title: key.to_string(),
            subtitle: String::new(),
            meta: None,
            open,
        }
    }

    #[test]
    fn shortcut_hints_name_the_systems_modifier() {
        let expected = if cfg!(target_os = "macos") {
            "⌘ N"
        } else {
            "Ctrl N"
        };
        assert_eq!(shortcut("N"), expected);
    }

    #[test]
    fn new_session_says_what_ending_the_open_session_keeps() {
        assert_eq!(new_session_hint(false, false), "Start a session");
        assert!(new_session_hint(true, true).starts_with("End this session"));
        assert!(new_session_hint(true, false).starts_with("Stop the agent"));
    }

    #[test]
    fn a_rail_button_names_itself_and_its_key_under_the_pointer() {
        let b = shortcut("B");
        assert_eq!(
            with_key(toggle_hint(false), "B"),
            format!("Collapse sidebar · {b}")
        );
        assert_eq!(
            with_key(toggle_hint(true), "B"),
            format!("Expand sidebar · {b}")
        );
        let n = shortcut("N");
        assert_eq!(
            rail_new_session_tip(false, true),
            format!("New session · {n}")
        );
        assert_eq!(
            rail_new_session_tip(true, false),
            format!("New session · {n}. Stop the agent before starting another session.")
        );
        let comma = shortcut(",");
        assert_eq!(settings_hint(false), format!("Settings · {comma}"));
        assert_eq!(
            settings_hint(true),
            format!("Settings. Finish setup there · {comma}")
        );
    }

    #[test]
    fn the_rails_buttons_centre_in_it_on_the_sidebars_own_insets() {
        // The 32 px New session and Settings stand 8 in, the sidebar's edge; the 24 px toggle
        // 12 in, where the header's name started.
        assert_eq!(rail_inset(tokens::button::LARGE.height), EDGE);
        assert_eq!(rail_inset(height::NAV_ROW), EDGE);
        assert_eq!(rail_inset(tokens::button::SMALL.height), HEADER_LEFT);
    }

    #[test]
    fn the_open_row_is_selected_only_while_the_session_screen_shows() {
        let groups = vec![
            (Group::NeedsYou, vec![row("left", false)]),
            (Group::Running, vec![row("other", false), row("open", true)]),
        ];
        assert_eq!(selected_row(&groups, true), Some(2));
        assert_eq!(selected_row(&groups, false), None);
        let none_open = vec![(Group::NeedsYou, vec![row("left", false)])];
        assert_eq!(selected_row(&none_open, true), None);
    }
}
