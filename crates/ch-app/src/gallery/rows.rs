//! The session row page: the board's ten row specimens, each a list of one on the shell tone
//! where the rows live, then a list of the seven states that can be clicked, so the band can be
//! watched gliding from the last row picked to the next, then the seven folded into the
//! sidebar's rail.

use ch_core::SessionState;
use ch_ui::Palette;
use ch_ui::tokens::{height, layout};
use gpui_kit::{
    AnyView, ClickEvent, Context, Div, IntoElement, ParentElement, Render, Stateful, Styled,
    Window, div, px, rgb,
};

use super::{figure, side, specs};
use crate::session_row::{Held, SessionList, SessionRow};
use crate::view_model::{Group, group_of};
use crate::widgets::eyebrow;

/// The board's row specimen: 240 px wide, on the shell's tone with its 10 px corner and 4 px
/// inside, as the sidebar holds its rows.
const SPEC_WIDTH: f32 = 240.0;
const SHELL_RADIUS: f32 = 10.0;
const SHELL_PAD: f32 = 4.0;
/// How far in from the rail's edge its 32 px rows stand, so they centre in it.
const RAIL_INSET: f32 = (layout::RAIL - height::NAV_ROW) / 2.0;
/// The project every specimen's second line names first.
const PROJECT: &str = "c-harness";

/// One of the board's row specimens.
struct Specimen {
    caption: &'static str,
    state: SessionState,
    title: &'static str,
    /// The second line after the project's name.
    detail: &'static str,
    meta: Option<&'static str>,
    selected: bool,
    held: Option<Held>,
}

impl Specimen {
    const fn state(
        caption: &'static str,
        state: SessionState,
        title: &'static str,
        detail: &'static str,
    ) -> Self {
        Self {
            caption,
            state,
            title,
            detail,
            meta: None,
            selected: false,
            held: None,
        }
    }

    /// The landed row the board uses to show a look that is not a state.
    const fn look(caption: &'static str) -> Self {
        Self::state(
            caption,
            SessionState::Landed,
            "Bound the setup check",
            "landed",
        )
    }

    fn row(&self, id: (&'static str, usize), p: Palette, reduce_motion: bool) -> SessionRow {
        let row = SessionRow::new(id, p, self.state, self.title, reduce_motion)
            .subtitle(subtitle(self.detail));
        let row = match self.meta {
            Some(meta) => row.meta(meta),
            None => row,
        };
        match self.held {
            Some(held) => row.hold(held),
            None => row,
        }
    }
}

/// The board's ten specimens in its order: one per session state, then hover, selected and
/// keyboard focus on a landed row.
const SPECIMENS: [Specimen; 10] = [
    Specimen::state(
        "Idle",
        SessionState::Idle,
        "Notes on the ledger format",
        "no run yet",
    ),
    Specimen::state(
        "Starting",
        SessionState::Starting,
        "Token crate: type scale",
        "starting",
    ),
    Specimen {
        meta: Some("0:42"),
        ..Specimen::state(
            "Running",
            SessionState::Running,
            "Token crate: type scale",
            "running a check",
        )
    },
    Specimen::state(
        "Needs you",
        SessionState::NeedsYou,
        "Fix flaky restore test",
        "waiting for approval",
    ),
    Specimen::state(
        "Ready for review",
        SessionState::NeedsReview,
        "Outbound notice wording",
        "4 files changed",
    ),
    Specimen::state(
        "Landed",
        SessionState::Landed,
        "Scroll anchoring on resume",
        "landed",
    ),
    Specimen::state(
        "Failed",
        SessionState::Failed,
        "Stop the whole process tree",
        "the agent exited early",
    ),
    Specimen {
        held: Some(Held::Hover),
        ..Specimen::look("Hover")
    },
    Specimen {
        selected: true,
        ..Specimen::look("Selected: a neutral band that glides from the last row")
    },
    Specimen {
        held: Some(Held::Focus),
        ..Specimen::look("Keyboard focus")
    },
];

/// The specimens that are a session state, which the live list is made of.
const STATES: usize = 7;

/// A specimen's second line: the project, then what the session is doing.
fn subtitle(detail: &str) -> String {
    format!("{PROJECT} · {detail}")
}

/// `live` is a [`LiveList`] in this column's palette.
pub(super) fn column(
    id: &'static str,
    p: Palette,
    live: AnyView,
    reduce_motion: bool,
) -> Stateful<Div> {
    side(id, p)
        .child(eyebrow(p, "Session row"))
        .child(specimens(p, reduce_motion))
        .child(eyebrow(p, "Selection, live"))
        .child(shell(p).child(live))
        .child(eyebrow(p, "Folded to the rail"))
        .child(rail(p, reduce_motion))
}

/// The seven state specimens' indices under the groups the sidebar puts them in, in its order.
fn rail_groups() -> Vec<(Group, Vec<usize>)> {
    Group::ALL
        .into_iter()
        .map(|group| {
            let rows = (0usize..)
                .zip(&SPECIMENS[..STATES])
                .filter(|(_, specimen)| group_of(specimen.state) == group)
                .map(|(i, _)| i)
                .collect();
            (group, rows)
        })
        .collect()
}

/// The seven states as the folded sidebar shows them: a hairline for each group and a mark for
/// each row, with the words under the pointer. The first row is the selected one.
fn rail(p: Palette, reduce_motion: bool) -> Div {
    let list = rail_groups().into_iter().fold(
        SessionList::new("rail-list", p, Some(0)).folded(),
        |list, (group, rows)| {
            let list = list.group(group.label(), rows.len());
            rows.into_iter().fold(list, |list, i| {
                list.row(SPECIMENS[i].row(("rail-row", i), p, reduce_motion))
            })
        },
    );
    div()
        .w(px(layout::RAIL))
        .py(px(SHELL_PAD))
        .pl(px(RAIL_INSET))
        .rounded(px(SHELL_RADIUS))
        .bg(rgb(p.surface))
        .child(div().w(px(height::NAV_ROW)).child(list))
}

/// The shell tone rows stand on.
fn shell(p: Palette) -> Div {
    div()
        .w(px(SPEC_WIDTH))
        .p(px(SHELL_PAD))
        .rounded(px(SHELL_RADIUS))
        .bg(rgb(p.surface))
}

fn specimens(p: Palette, reduce_motion: bool) -> Div {
    (0usize..)
        .zip(&SPECIMENS)
        .fold(specs(), |line, (i, specimen)| {
            let list = SessionList::new(("spec-list", i), p, specimen.selected.then_some(0))
                .row(specimen.row(("spec-row", i), p, reduce_motion));
            line.child(figure(p, shell(p).child(list), specimen.caption))
        })
}

/// The seven state specimens as one list that can be clicked. The band starts on the first.
pub(super) struct LiveList {
    palette: Palette,
    selected: usize,
}

impl LiveList {
    pub(super) fn new(palette: Palette) -> Self {
        Self {
            palette,
            selected: 0,
        }
    }
}

impl Render for LiveList {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;
        let reduce_motion = cx.reduce_motion();
        (0usize..).zip(&SPECIMENS[..STATES]).fold(
            SessionList::new("live-list", p, Some(self.selected)),
            |list, (i, specimen)| {
                let pick = cx.listener(move |this: &mut Self, _: &ClickEvent, _, cx| {
                    this.selected = i;
                    cx.notify();
                });
                list.row(
                    specimen
                        .row(("live-row", i), p, reduce_motion)
                        .on_click(pick),
                )
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{RAIL_INSET, SPECIMENS, STATES, Specimen, rail_groups, subtitle};
    use crate::session_row::Held;
    use crate::view_model::{Group, SESSION_STATES};

    #[test]
    fn the_rail_shows_each_state_once_under_the_sidebars_groups() {
        let groups = rail_groups();
        let order: Vec<Group> = groups.iter().map(|(group, _)| *group).collect();
        assert_eq!(order, Group::ALL);
        assert!(groups.iter().all(|(_, rows)| !rows.is_empty()));
        let mut shown: Vec<usize> = groups.into_iter().flat_map(|(_, rows)| rows).collect();
        shown.sort_unstable();
        assert_eq!(shown, (0..STATES).collect::<Vec<_>>());
        assert_eq!(RAIL_INSET, 8.0);
    }

    #[test]
    fn the_specimens_are_the_boards_ten_in_its_order() {
        let captions = SPECIMENS.each_ref().map(|specimen| specimen.caption);
        assert_eq!(
            captions,
            [
                "Idle",
                "Starting",
                "Running",
                "Needs you",
                "Ready for review",
                "Landed",
                "Failed",
                "Hover",
                "Selected: a neutral band that glides from the last row",
                "Keyboard focus",
            ]
        );
    }

    #[test]
    fn the_live_list_is_every_session_state_in_the_core_order() {
        let states: Vec<_> = SPECIMENS[..STATES].iter().map(|s| s.state).collect();
        assert_eq!(states, SESSION_STATES);
    }

    #[test]
    fn only_the_running_row_shows_a_time() {
        for specimen in &SPECIMENS {
            let expected = (specimen.caption == "Running").then_some("0:42");
            assert_eq!(specimen.meta, expected, "{}", specimen.caption);
        }
    }

    #[test]
    fn each_look_is_shown_once_and_never_on_a_state_specimen() {
        let looks: Vec<(&str, bool, Option<Held>)> = SPECIMENS
            .iter()
            .filter(|s| s.selected || s.held.is_some())
            .map(|s| (s.caption, s.selected, s.held))
            .collect();
        assert_eq!(
            looks,
            [
                ("Hover", false, Some(Held::Hover)),
                (
                    "Selected: a neutral band that glides from the last row",
                    true,
                    None
                ),
                ("Keyboard focus", false, Some(Held::Focus)),
            ]
        );
        assert!(
            SPECIMENS[STATES..]
                .iter()
                .all(|s: &Specimen| s.title == "Bound the setup check")
        );
    }

    #[test]
    fn a_second_line_names_the_project_first() {
        assert_eq!(subtitle("landed"), "c-harness · landed");
    }
}
