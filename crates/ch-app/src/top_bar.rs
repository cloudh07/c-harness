//! The board's top bar: the session's mark, its title and where it stands on the left, then how
//! full the context is, what the run has cost and the session's buttons on the right.
//!
//! The session screen and the gallery draw it from the same [`Bar`], and [`standing`] and
//! [`stop_run`] read a session into it, so both show each state by the same rules.

use ch_core::{FailureKind, SessionState};
use ch_ui::cells::{BAR, State};
use ch_ui::{Palette, cell_row, ring, tokens};
use gpui_kit::base::Button;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, Div, FontWeight, IntoElement, ParentElement, SharedString, Styled, div, px, rgb,
};

use crate::assets::{Icon, icon};
use crate::cells::{cells, mark};
use crate::composer_card::{self as card, Hold, Status};
use crate::parts::tabular;
use crate::ring::turning;
use crate::session_view::is_working;
use crate::view_model::{ContextLine, StatusMark, row_mark, state_label};
use crate::widgets::{Face, Run, Tone, sized_busy_button, sized_icon_button};

/// Between the mark, the title and the status word.
const GAP: f32 = 10.0;
const PAD_LEFT: f32 = 20.0;
const PAD_RIGHT: f32 = 12.0;
/// Between the reading and the buttons on the right.
const RIGHT_GAP: f32 = 12.0;
/// Between the meter's cells and its words.
const METER_GAP: f32 = 8.0;
/// On each side of the dot between the context and the cost.
const DOT_GAP: f32 = 6.0;
/// The mark's slot, as wide as the bar's nine cells.
const MARK: f32 = 16.0;

const NOT_STARTED: &str = "Not started";
const DISCONNECTED: &str = "Disconnected";

/// What leads the bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// The state's mark, as its sidebar row shows it.
    Shown(StatusMark),
    /// The runner is gone, whatever the last state was.
    Disconnected,
}

/// What the run has cost so far, and whether that reached the cap.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cost {
    pub text: String,
    pub capped: bool,
}

/// Everything the bar shows apart from its buttons.
#[derive(Clone, Debug)]
pub struct Bar {
    pub mark: Mark,
    pub title: SharedString,
    pub status: &'static str,
    pub context: Option<ContextLine>,
    pub cost: Option<Cost>,
}

/// The mark and the status word for a session, or for none yet. A failure only a person can
/// clear, such as a land the secret scan refused, reads as Needs your answer, which is also the
/// inbox row it sits in.
pub fn standing(
    state: Option<SessionState>,
    failure: Option<FailureKind>,
    disconnected: bool,
) -> (Mark, &'static str) {
    if disconnected {
        return (Mark::Disconnected, DISCONNECTED);
    }
    let Some(state) = state else {
        return (Mark::Shown(StatusMark::Cells(State::Idle)), NOT_STARTED);
    };
    let state = if state == SessionState::Failed && failure == Some(FailureKind::NeedsHuman) {
        SessionState::NeedsYou
    } else {
        state
    };
    (Mark::Shown(row_mark(state)), state_label(state))
}

/// How the bar's Stop button stands, or `None` while there is nothing to stop. It shows while
/// Esc would stop the run, and stays as Stopping until the agent has stopped.
pub fn stop_run(status: Status) -> Option<Run> {
    if card::shape(status).takes.esc_stops() {
        return Some(Run::Ready);
    }
    let Status::Live(live) = status else {
        return None;
    };
    (live.stopping && live.hold != Hold::Closed && is_working(live.state)).then_some(Run::InFlight)
}

/// Stop, beside the session's other buttons.
pub fn stop_button(id: &str, p: Palette, run: Run) -> Button {
    sized_busy_button(
        p,
        SharedString::from(format!("{id}-stop")),
        &Face::icon(Icon::Stop, "Stop"),
        "Stopping",
        Tone::Plain,
        tokens::button::SMALL,
        run,
    )
}

/// Saves the transcript to a file.
pub fn export_button(id: &str, p: Palette) -> Button {
    sized_icon_button(
        p,
        SharedString::from(format!("{id}-export")),
        Icon::Download,
        "Export transcript",
        Tone::Ghost,
        tokens::button::SMALL,
        true,
    )
}

/// Shows or hides the inspector, and looks pressed while it is open.
pub fn inspector_button(id: &str, p: Palette, open: bool) -> Button {
    sized_icon_button(
        p,
        SharedString::from(format!("{id}-inspector")),
        Icon::PanelRight,
        "Toggle inspector",
        Tone::Ghost,
        tokens::button::SMALL,
        true,
    )
    .when(open, |b| b.bg(rgb(p.hover)))
}

/// The bar, with `actions` at its right end.
pub fn top_bar(
    id: &str,
    p: Palette,
    bar: &Bar,
    actions: impl IntoIterator<Item = AnyElement>,
    reduce_motion: bool,
) -> Div {
    let ui = tokens::text::UI;
    let meta = tokens::text::META;
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(GAP))
        .h(px(tokens::height::BAR))
        .pl(px(PAD_LEFT))
        .pr(px(PAD_RIGHT))
        .border_b_1()
        .border_color(rgb(p.border))
        .text_size(px(ui.size))
        .line_height(px(ui.line))
        .text_color(rgb(p.text))
        .child(bar_mark(id, p, bar.mark, reduce_motion))
        .child(
            div()
                .min_w_0()
                .truncate()
                .font_weight(FontWeight::SEMIBOLD)
                .child(bar.title.clone()),
        )
        .child(
            div()
                .flex_none()
                .whitespace_nowrap()
                .text_size(px(meta.size))
                .line_height(px(meta.line))
                .text_color(rgb(p.text_muted))
                .child(bar.status),
        )
        .child(
            div()
                .ml_auto()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(RIGHT_GAP))
                .children(reading(id, p, bar.context.as_ref(), bar.cost.as_ref()))
                .children(actions),
        )
}

fn bar_mark(id: &str, p: Palette, shown: Mark, reduce_motion: bool) -> AnyElement {
    let id = SharedString::from(format!("{id}-mark"));
    match shown {
        Mark::Shown(StatusMark::Cells(state)) => {
            mark(id, &p, state, BAR, BAR.side(), reduce_motion)
        }
        Mark::Shown(StatusMark::Ring) => turning(id, ring::LG, p.text_muted, reduce_motion),
        Mark::Disconnected => icon(Icon::Plug, px(MARK), p.signal).into_any_element(),
    }
}

/// One piece of the reading's words, and whether it warns.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Words {
    text: String,
    warns: bool,
}

/// The reading's words in order: the context, then the cost, which warns once it reaches the
/// cap. The meter's own cells say when the context is nearly full.
fn tail(context: Option<&ContextLine>, cost: Option<&Cost>) -> Vec<Words> {
    let context = context.map(|line| Words {
        text: line.words.clone(),
        warns: false,
    });
    let cost = cost.map(|cost| Words {
        text: cost.text.clone(),
        warns: cost.capped,
    });
    context.into_iter().chain(cost).collect()
}

/// The meter's cells, when the window is known, and the words after them, or `None` before
/// there is anything to read.
fn reading(
    id: &str,
    p: Palette,
    context: Option<&ContextLine>,
    cost: Option<&Cost>,
) -> Option<Div> {
    let words = tail(context, cost);
    if words.is_empty() {
        return None;
    }
    let meta = tokens::text::META;
    let meter = context.and_then(|line| line.cells).map(|percent| {
        // The meter's cells never blink, so whether motion is reduced makes no difference here.
        cells(
            SharedString::from(format!("{id}-meter")),
            &p,
            &cell_row::meter(percent),
            false,
        )
    });
    let parts = words.into_iter().enumerate().flat_map(move |(i, words)| {
        let dot = (i > 0).then(|| {
            div()
                .text_color(rgb(p.text_faint))
                .child("·")
                .into_any_element()
        });
        let text = div()
            .when(words.warns, |d| d.text_color(rgb(p.signal)))
            .child(words.text)
            .into_any_element();
        dot.into_iter().chain([text])
    });
    Some(
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(METER_GAP))
            .text_size(px(meta.size))
            .line_height(px(meta.line))
            .text_color(rgb(p.text_muted))
            .whitespace_nowrap()
            .children(meter)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(DOT_GAP))
                    .font_features(tabular())
                    .children(parts),
            ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn live(state: SessionState, hold: Hold, stopping: bool) -> Status {
        Status::Live(card::Live {
            hold,
            state,
            can_prompt: true,
            stopping,
        })
    }

    #[test]
    fn a_session_stands_as_its_row_shows_it() {
        assert_eq!(
            standing(Some(SessionState::Running), None, false),
            (Mark::Shown(StatusMark::Cells(State::Working)), "Running"),
            "a running session shows the moving Working cells, not the ring"
        );
        assert_eq!(
            standing(Some(SessionState::Starting), None, false),
            (Mark::Shown(StatusMark::Ring), "Starting")
        );
        assert_eq!(
            standing(Some(SessionState::NeedsYou), None, false),
            (
                Mark::Shown(StatusMark::Cells(State::NeedsYou)),
                "Needs your answer"
            )
        );
        assert_eq!(
            standing(None, None, false),
            (Mark::Shown(StatusMark::Cells(State::Idle)), "Not started")
        );
    }

    #[test]
    fn a_failure_only_a_person_can_clear_asks_for_them() {
        assert_eq!(
            standing(
                Some(SessionState::Failed),
                Some(FailureKind::NeedsHuman),
                false
            ),
            standing(Some(SessionState::NeedsYou), None, false)
        );
        assert_eq!(
            standing(
                Some(SessionState::Failed),
                Some(FailureKind::Permanent),
                false
            ),
            (Mark::Shown(StatusMark::Cells(State::Failed)), "Failed")
        );
        assert_eq!(
            standing(Some(SessionState::Failed), None, false),
            (Mark::Shown(StatusMark::Cells(State::Failed)), "Failed")
        );
        assert_eq!(
            standing(
                Some(SessionState::Running),
                Some(FailureKind::NeedsHuman),
                false
            ),
            standing(Some(SessionState::Running), None, false),
            "a failure left over from an earlier run does not hide what the session does now"
        );
    }

    #[test]
    fn a_lost_runner_says_so_whatever_the_state() {
        for state in [
            None,
            Some(SessionState::Running),
            Some(SessionState::Landed),
        ] {
            assert_eq!(
                standing(state, None, true),
                (Mark::Disconnected, "Disconnected"),
                "{state:?}"
            );
        }
    }

    #[test]
    fn stop_shows_while_esc_would_stop_the_run() {
        assert_eq!(
            stop_run(live(SessionState::Running, Hold::Free, false)),
            Some(Run::Ready)
        );
        assert_eq!(
            stop_run(live(SessionState::NeedsYou, Hold::Free, false)),
            Some(Run::Ready)
        );
        assert_eq!(
            stop_run(live(SessionState::Running, Hold::Free, true)),
            Some(Run::InFlight),
            "stopping"
        );
    }

    #[test]
    fn there_is_nothing_to_stop_at_rest_or_once_the_runner_is_gone() {
        for status in [
            live(SessionState::Running, Hold::Closed, true),
            live(SessionState::Running, Hold::Closed, false),
            live(SessionState::Idle, Hold::Free, false),
            live(SessionState::Landed, Hold::Free, false),
            live(SessionState::NeedsReview, Hold::Free, false),
            Status::Launching,
            Status::Resuming,
            Status::New { ready: true },
        ] {
            assert_eq!(stop_run(status), None, "{status:?}");
        }
    }

    fn context(words: &str) -> ContextLine {
        ContextLine {
            cells: Some(38),
            words: words.to_string(),
        }
    }

    fn cost(text: &str, capped: bool) -> Cost {
        Cost {
            text: text.to_string(),
            capped,
        }
    }

    fn words(text: &str, warns: bool) -> Words {
        Words {
            text: text.to_string(),
            warns,
        }
    }

    #[test]
    fn the_reading_says_the_context_then_the_cost() {
        assert_eq!(
            tail(Some(&context("38% context")), Some(&cost("$0.42", false))),
            [words("38% context", false), words("$0.42", false)]
        );
        assert_eq!(
            tail(None, Some(&cost("$0.42", false))),
            [words("$0.42", false)]
        );
        assert_eq!(
            tail(Some(&context("38% context")), None),
            [words("38% context", false)]
        );
        assert_eq!(tail(None, None), Vec::<Words>::new());
    }

    #[test]
    fn only_a_cost_at_the_cap_warns() {
        assert_eq!(
            tail(
                Some(&context("86% context, nearly full")),
                Some(&cost("$5.02 of $5.00 cap", true))
            ),
            [
                words("86% context, nearly full", false),
                words("$5.02 of $5.00 cap", true)
            ]
        );
    }
}
