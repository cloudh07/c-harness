//! The top bar page: the board's bar in each state a session goes through, read with the rules
//! the session screen uses, so the mark, the status word, the reading and Stop are the app's own.

use ch_core::{ContextReading, ContextState, FailureKind, SessionState, UsageTotals};
use ch_ui::Palette;
use gpui_kit::{Div, InteractiveElement, IntoElement, ParentElement, Stateful, Styled, div, px};

use super::{figure, side};
use crate::composer_card::{Hold, Live, Status};
use crate::top_bar::{
    Bar, Cost, export_button, inspector_button, standing, stop_button, stop_run, top_bar,
};
use crate::view_model::{context_line, cost_label};
use crate::widgets::eyebrow;

/// As wide as half the gallery window allows; the session's bar is wider.
const SPECIMEN: f32 = 600.0;
const TITLE: &str = "Fix flaky restore test";
const NEW_TITLE: &str = "New session";
const WINDOW: u64 = 200_000;
/// The cap the board's capped state reached, in cents.
const CAP: u32 = 500;

/// What a run has cost so far.
struct Spend {
    usd: f64,
    /// The cost cap in cents, when one is set.
    cap: Option<u32>,
    /// Whether the run reached the cap.
    hit: bool,
}

/// One of the board's top bar states.
struct State {
    caption: &'static str,
    title: &'static str,
    session: Option<SessionState>,
    failure: Option<FailureKind>,
    disconnected: bool,
    composer: Status,
    context: ContextState,
    spend: Option<Spend>,
}

const fn live(state: SessionState, hold: Hold, can_prompt: bool, stopping: bool) -> Status {
    Status::Live(Live {
        hold,
        state,
        can_prompt,
        stopping,
    })
}

const fn known(tokens: u64) -> ContextState {
    ContextState::Known(ContextReading {
        tokens,
        window: Some(WINDOW),
    })
}

const fn spent(usd: f64) -> Spend {
    Spend {
        usd,
        cap: None,
        hit: false,
    }
}

/// The board's states, from a session not yet started to one whose runner is gone.
const STATES: [State; 12] = [
    State {
        caption: "Not started: nothing has run, so there is no reading and nothing to stop",
        title: NEW_TITLE,
        session: None,
        failure: None,
        disconnected: false,
        composer: Status::New { ready: true },
        context: ContextState::NotRead,
        spend: None,
    },
    State {
        caption: "Needs your answer: the run holds on a request, so Stop stays",
        title: TITLE,
        session: Some(SessionState::NeedsYou),
        failure: None,
        disconnected: false,
        composer: live(SessionState::NeedsYou, Hold::Free, false, false),
        context: known(76_000),
        spend: Some(spent(0.42)),
    },
    State {
        caption: "Running: the Working cells move and the meter fills as the context grows",
        title: TITLE,
        session: Some(SessionState::Running),
        failure: None,
        disconnected: false,
        composer: live(SessionState::Running, Hold::Free, false, false),
        context: known(104_000),
        spend: Some(spent(0.61)),
    },
    State {
        caption: "Starting: the ring turns until the runner answers",
        title: TITLE,
        session: Some(SessionState::Starting),
        failure: None,
        disconnected: false,
        composer: Status::Launching,
        context: ContextState::NotRead,
        spend: None,
    },
    State {
        caption: "Stopping: Stop holds until the agent has stopped",
        title: TITLE,
        session: Some(SessionState::Running),
        failure: None,
        disconnected: false,
        composer: live(SessionState::Running, Hold::Free, false, true),
        context: known(104_000),
        spend: Some(spent(0.61)),
    },
    State {
        caption: "Waiting for a prompt: the turn is over and nothing runs, so Stop leaves",
        title: TITLE,
        session: Some(SessionState::Idle),
        failure: None,
        disconnected: false,
        composer: live(SessionState::Idle, Hold::Free, true, false),
        context: known(118_000),
        spend: Some(spent(0.74)),
    },
    State {
        caption: "At the cap, nearly full: the meter's words warn, and the cost turns to the \
                  signal color",
        title: TITLE,
        session: Some(SessionState::Idle),
        failure: None,
        disconnected: false,
        composer: live(SessionState::Idle, Hold::Cap(CAP), true, false),
        context: known(172_000),
        spend: Some(Spend {
            usd: 5.0,
            cap: Some(CAP),
            hit: true,
        }),
    },
    State {
        caption: "Compacting: the meter waits for a new reading while the context shrinks",
        title: TITLE,
        session: Some(SessionState::Running),
        failure: None,
        disconnected: false,
        composer: live(SessionState::Running, Hold::Free, false, false),
        context: ContextState::Compacting,
        spend: Some(spent(0.88)),
    },
    State {
        caption: "Landed: the reading stays as the session ended",
        title: TITLE,
        session: Some(SessionState::Landed),
        failure: None,
        disconnected: false,
        composer: live(SessionState::Landed, Hold::Free, false, false),
        context: known(120_000),
        spend: Some(spent(0.93)),
    },
    State {
        caption: "Failed: the run stopped on an error",
        title: TITLE,
        session: Some(SessionState::Failed),
        failure: Some(FailureKind::Permanent),
        disconnected: false,
        composer: live(SessionState::Failed, Hold::Free, true, false),
        context: known(64_000),
        spend: Some(spent(0.37)),
    },
    State {
        caption: "A failure only you can clear, such as a land the secret scan refused, asks \
                  for your answer",
        title: TITLE,
        session: Some(SessionState::Failed),
        failure: Some(FailureKind::NeedsHuman),
        disconnected: false,
        composer: live(SessionState::Failed, Hold::Free, true, false),
        context: known(64_000),
        spend: Some(spent(0.37)),
    },
    State {
        caption: "Disconnected: the runner is gone, so the plug takes the mark's place and \
                  Stop leaves",
        title: TITLE,
        session: Some(SessionState::Running),
        failure: None,
        disconnected: true,
        composer: live(SessionState::Running, Hold::Closed, false, false),
        context: known(90_000),
        spend: Some(spent(0.55)),
    },
];

pub(super) fn column(id: &'static str, p: Palette, reduce_motion: bool) -> Stateful<Div> {
    STATES.iter().enumerate().fold(
        side(id, p).child(eyebrow(p, "Top bar")),
        |column, (i, state)| {
            let body =
                div()
                    .id(i)
                    .child(specimen(&format!("{id}-bar-{i}"), p, state, reduce_motion));
            column.child(figure(p, body, state.caption))
        },
    )
}

/// The bar a state reads as, the way the session's header builds it.
fn bar(state: &State) -> Bar {
    let (mark, status) = standing(state.session, state.failure, state.disconnected);
    Bar {
        mark,
        title: state.title.into(),
        status,
        context: context_line(state.context),
        cost: state.spend.as_ref().and_then(cost),
    }
}

fn cost(spend: &Spend) -> Option<Cost> {
    let totals = UsageTotals {
        turns: 1,
        cost_usd: Some(spend.usd),
        tokens_complete: true,
        cost_complete: true,
        ..UsageTotals::default()
    };
    cost_label(&totals, spend.cap).map(|text| Cost {
        text,
        capped: spend.hit,
    })
}

fn specimen(id: &str, p: Palette, state: &State, reduce_motion: bool) -> Div {
    let stop = stop_run(state.composer).map(|run| stop_button(id, p, run).into_any_element());
    // The session's own buttons show once it is live, as the header adds them.
    let tools = matches!(state.composer, Status::Live(_)).then(|| {
        [
            export_button(id, p).into_any_element(),
            inspector_button(id, p, false).into_any_element(),
        ]
    });
    let actions = stop.into_iter().chain(tools.into_iter().flatten());
    div()
        .w(px(SPECIMEN))
        .child(top_bar(id, p, &bar(state), actions, reduce_motion))
}

#[cfg(test)]
mod tests {
    use ch_ui::cells::State as Cells;

    use super::*;
    use crate::top_bar::Mark;
    use crate::view_model::StatusMark;
    use crate::widgets::Run;

    #[test]
    fn stop_shows_where_the_board_draws_it() {
        let stops: Vec<_> = STATES
            .iter()
            .map(|state| stop_run(state.composer))
            .collect();
        assert_eq!(
            stops,
            [
                None,
                Some(Run::Ready),
                Some(Run::Ready),
                None,
                Some(Run::InFlight),
                None,
                None,
                Some(Run::Ready),
                None,
                None,
                None,
                None,
            ]
        );
    }

    #[test]
    fn each_state_stands_as_its_caption_says() {
        let standing: Vec<_> = STATES
            .iter()
            .map(|state| {
                let bar = bar(state);
                (bar.mark, bar.status)
            })
            .collect();
        let cells = |state| Mark::Shown(StatusMark::Cells(state));
        assert_eq!(
            standing,
            [
                (cells(Cells::Idle), "Not started"),
                (cells(Cells::NeedsYou), "Needs your answer"),
                (cells(Cells::Working), "Running"),
                (Mark::Shown(StatusMark::Ring), "Starting"),
                (cells(Cells::Working), "Running"),
                (cells(Cells::Idle), "Waiting for a prompt"),
                (cells(Cells::Idle), "Waiting for a prompt"),
                (cells(Cells::Working), "Running"),
                (cells(Cells::Landed), "Landed"),
                (cells(Cells::Failed), "Failed"),
                (cells(Cells::NeedsYou), "Needs your answer"),
                (Mark::Disconnected, "Disconnected"),
            ]
        );
    }

    #[test]
    fn the_reading_says_what_the_board_shows() {
        let reading = |i: usize| {
            let bar = bar(&STATES[i]);
            let context = bar.context.map(|line| (line.cells, line.words));
            let cost = bar.cost.map(|cost| (cost.text, cost.capped));
            (context, cost)
        };
        assert_eq!(reading(0), (None, None), "nothing has run");
        assert_eq!(
            reading(2),
            (
                Some((Some(52), "52% context".to_string())),
                Some(("$0.61".to_string(), false))
            )
        );
        assert_eq!(
            reading(6),
            (
                Some((Some(86), "86% context, nearly full".to_string())),
                Some(("$5.00 of $5.00 cap".to_string(), true))
            )
        );
        assert_eq!(
            reading(7).0,
            Some((None, "Compacting context…".to_string())),
            "no cells while the context shrinks"
        );
    }
}
