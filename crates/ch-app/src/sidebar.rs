//! The sidebar as the board draws it (§5.1): the app's name, a new session, the sessions grouped
//! by what they ask of the person, and Settings at the foot.

use ch_ui::Status;
use ch_ui::tokens::{self, height, layout, radius, space};
use gpui_kit::base::Button;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    ClickEvent, Context, Div, ElementId, InteractiveElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::assets::{Icon, icon};
use crate::parts::{kbd, skeleton};
use crate::session_row::{SessionList, SessionRow, focus_inset};
use crate::view_model::{Group, SidebarRow, grouped};
use crate::widgets::{Tone, icon_text_button, on_ground, tip};
use crate::{Screen, Shell, brand, driver};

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

/// A shortcut as the hints print it: the modifier, then the key.
fn shortcut(key: &str) -> String {
    format!("{MODIFIER} {key}")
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

impl Shell {
    pub(crate) fn sidebar(&self, cx: &mut Context<Self>) -> Div {
        let p = self.palette;
        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(layout::SIDEBAR))
            .h_full()
            .bg(rgb(p.surface))
            .border_r_1()
            .border_color(rgb(p.border))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .h(px(height::BAR))
                    .pl(px(HEADER_LEFT))
                    .pr(px(EDGE))
                    .child(brand::lockup(p)),
            )
            .child(self.new_session_button(cx))
            .child(self.session_list(cx))
            .child(self.settings_row(cx))
    }

    fn new_session_button(&self, cx: &mut Context<Self>) -> Div {
        let p = self.palette;
        let (can_start, live) = {
            let session = self.session.read(cx);
            (session.can_start_new(), session.state().is_some())
        };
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

    /// The sessions under their groups. While the folder is still being searched for sessions an
    /// earlier run left, a skeleton stands below what is already known.
    fn session_list(&self, cx: &mut Context<Self>) -> Div {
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
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .px(px(EDGE))
            .child(list)
            .when(scanning, |list| list.child(skeleton(p)))
    }

    fn settings_row(&self, cx: &mut Context<Self>) -> Div {
        let p = self.palette;
        let needs_setup = self.session.read(cx).needs_setup();
        let active = self.screen == Screen::Settings;
        let style = tokens::text::ROW;
        let caption = tokens::text::CAPTION;
        let row = Button::new("nav-settings")
            .accessibility_label("Settings")
            .w_full()
            .h(px(height::NAV_ROW))
            .justify_start()
            .items_center()
            .gap(px(EDGE))
            .px(px(space::ROW_PADDING_X))
            .rounded(px(radius::CONTROL))
            .text_size(px(style.size))
            .line_height(px(style.line))
            .text_color(rgb(p.text))
            .cursor_pointer()
            .when(active, |row| row.bg(rgb(p.active)))
            .when(!active, |row| row.hover(move |s| s.bg(rgb(p.hover))))
            .focus_visible(move |s| s.shadow(focus_inset(p)))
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
