//! The thread in the middle of the screen: each prompt, the reply it got, and what the agent did
//! along the way.

use ch_core::{Notice, RESTORE_NOTICE, SessionState};
use ch_ui::ring::MD;
use ch_ui::thread::column;
use ch_ui::{Palette, Status};
use gpui_kit::{ClickEvent, Context, Div, ParentElement, Styled, div, px};

use super::follow::Follow;
use super::marks::{self, Marker};
use super::message::finish_settings;
use super::turn::{self, Turn};
use super::{Live, OpenSettings, Phase, SessionView, now};
use crate::assets::{Icon, icon};
use crate::panels;
use crate::question_card::{Drafts, question_cards};
use crate::reply_rows::{End, SHOWN_CHARS, prompt_bubble};
use crate::ring::in_flight;
use crate::thread_rows::{empty_thread, restoring_marker, settled};
use crate::view_model::{EMPTY_RUN_NOTE, stopped};
use crate::widgets::{Callout, Tone, button, callout, card, card_fill, muted, on_ground};

const INLINE_ICON: f32 = 14.0;
const DISCONNECTED: &str = "The runner disconnected, so nothing more will arrive. Work that has \
     not landed stays in its worktree. Start a new session to keep going.";

impl SessionView {
    pub(super) fn body(&self, cx: &mut Context<Self>) -> Div {
        let p = self.palette;
        match &self.phase {
            Phase::Empty => self.empty_state(cx),
            Phase::Launching { prompt, .. } => div()
                .flex()
                .flex_col()
                .gap_4()
                .child(prompt_bubble("launch-prompt", p, prompt.clone()))
                .child(working(p, "Checking the runner and creating the worktree.")),
            Phase::Resuming { .. } => div().flex().flex_col().gap_4().child(working(
                p,
                "Starting the runner again in the session's worktree.",
            )),
            Phase::LaunchFailed { prompt, message } => div()
                .flex()
                .flex_col()
                .gap_4()
                .child(prompt_bubble("failed-prompt", p, prompt.clone()))
                .child(callout(p, Callout::Error, launch_failed(message)))
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(
                            button(p, "retry", "Try again", Tone::Primary, true).on_click(
                                cx.listener(|this, _: &ClickEvent, _, cx| this.retry(cx)),
                            ),
                        )
                        .child(
                            button(p, "failed-settings", "Open Settings", Tone::Plain, true)
                                .on_click(
                                    cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(OpenSettings)),
                                ),
                        ),
                ),
            Phase::Live(live) => self.live_thread(live, cx),
        }
    }

    /// The board's empty thread, then what Settings still needs and the sessions an earlier run
    /// left behind.
    fn empty_state(&self, cx: &mut Context<Self>) -> Div {
        let p = self.palette;
        let problems = self.settings.problems();
        let setup = (!problems.is_empty()).then(|| {
            div()
                .flex()
                .flex_col()
                .items_start()
                .gap_2()
                .child(div().w_full().child(callout(
                    p,
                    Callout::Warning,
                    finish_settings(&problems),
                )))
                .child(
                    button(p, "open-settings", "Open Settings", Tone::Primary, true)
                        .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(OpenSettings))),
                )
        });
        div()
            .flex()
            .flex_col()
            .gap(px(column::GAP))
            .child(empty_thread("empty-thread", p, cx.reduce_motion()))
            .children(setup)
            .children(self.leftovers_card(cx))
    }

    fn live_thread(&self, live: &Live, cx: &mut Context<Self>) -> Div {
        let p = self.palette;
        let session = live.driver.session();
        let reduce_motion = cx.reduce_motion();
        let ask_review = session.state() == SessionState::NeedsReview && !self.review_open;
        let landing = if self.review_open {
            None
        } else {
            panels::landing(p, session.landing(), &self.settings.github_repo)
        };
        let turns = live.turns.len();
        // Every row is keyed so the scroll area can hold the one being read where it is.
        let follow = &self.follow;
        let row = |key: &'static str, child: Option<Div>| child.map(|c| follow.row(key, c));
        div()
            .flex()
            .flex_col()
            .gap(px(column::GAP))
            .children(row(
                "hidden",
                (live.hidden > 0).then(|| muted(p, hidden_note(live.hidden))),
            ))
            .children(live.turns.iter().enumerate().map(|(i, (prompt, reply))| {
                // Keys are positions, and stay on their turn: earlier turns are only put in front
                // before this run has a turn of its own (no prompt goes out while they load), and
                // a reload that replaces the thread also resets the follow.
                let id = format!("turn-{i}");
                let past = Turn {
                    id: &id,
                    prompt,
                    reply,
                    room: SHOWN_CHARS,
                    calls: live.traces.past(i, turns),
                    end: (!reply.is_empty()).then_some(End::Complete { held: false }),
                    approvals: &[],
                    questions: Vec::new(),
                    settled: live.answers.past(i, turns),
                    current: false,
                    marker: marker_of(live, live.marks.past(i, turns)),
                };
                let view = turn::turn(cx, p, &live.traces, past, reduce_motion);
                follow.row(id, view)
            }))
            .children(row(
                "turn-now",
                current_turn(cx, p, live, (follow, &self.drafts), reduce_motion),
            ))
            .children(row(
                "restoring-foot",
                restore_at_foot(live)
                    .map(|number| restoring_marker("restoring-foot", p, number, reduce_motion)),
            ))
            .children(row(
                "restored",
                restored(session.notices()).map(|words| settled(p, Icon::Undo, words)),
            ))
            .children(row(
                "empty-run",
                (session.run_was_empty() && session.checkpoints_on())
                    .then(|| muted(p, EMPTY_RUN_NOTE)),
            ))
            .children(row("failure", panels::failure(p, session.failure())))
            .children(row("warnings", panels::warnings(p, session.warnings())))
            .children(row(
                "notices",
                panels::notices(p, &other_notices(session.notices())),
            ))
            .children(row(
                "disconnected",
                self.disconnected()
                    .then(|| callout(p, Callout::Warning, DISCONNECTED)),
            ))
            .children(row(
                "review-prompt",
                ask_review.then(|| self.review_prompt(cx)),
            ))
            .children(row("evidence", panels::evidence(p, session.evidence())))
            .children(row("diff", panels::diff(p, session.last_diff())))
            .children(row("turn-diff", panels::turn_diff(p, session.turn_diff())))
            .children(row("landing", landing))
            .children(row("log", panels::log(p, live.driver.log())))
    }

    /// Shown in the thread when the agent is done and the inspector is closed, so the next
    /// step is never hidden.
    fn review_prompt(&self, cx: &mut Context<Self>) -> Div {
        let p = self.palette;
        card(p)
            .flex_row()
            .items_center()
            .gap_3()
            .child(icon(
                Icon::CircleDot,
                px(INLINE_ICON + 2.0),
                p.status(Status::Review),
            ))
            .child(
                div()
                    .flex_1()
                    .text_sm()
                    .child("The agent finished. Review the changes and land them."),
            )
            .child(
                on_ground(
                    button(p, "open-review", "Review changes", Tone::Primary, true),
                    p,
                    card_fill(p),
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_review(cx))),
            )
    }
}

/// The turn in progress, or the one that just ended. A resumed session has none until the first
/// prompt: only a line while the earlier conversation loads, or the activity line while the
/// agent is still on a turn it began before the resume. Approvals and questions the agent waits
/// on are cards in this turn for as long as the runner is there to take an answer, whatever the
/// session's state reads, so a card is never left with no way to answer it. A question card
/// draws what the person has picked or typed so far from `drafts`. While the person reads, the
/// reply keeps the start `follow` holds, so its text does not slide up under them.
fn current_turn(
    cx: &Context<SessionView>,
    p: Palette,
    live: &Live,
    (follow, drafts): (&Follow, &Drafts),
    reduce_motion: bool,
) -> Option<Div> {
    let reply = live.driver.reply();
    let calls = live.driver.run_tool_calls();
    let end = now::end(live);
    let session = live.driver.session();
    let (approvals, pending) = if live.driver.closed() {
        (&[][..], &[][..])
    } else {
        (session.pending_approvals(), session.pending_questions())
    };
    let questions = question_cards(p, pending, drafts, reduce_motion, cx);
    let settled = live.answers.now();
    let waiting = !approvals.is_empty() || !questions.is_empty();
    if live.prompt.is_empty() && reply.is_empty() && calls.is_empty() && !waiting {
        if live.driver.loading_history() && !live.driver.closed() {
            return Some(working(p, "Loading the earlier conversation."));
        }
        if !matches!(end, Some(End::Going(_))) && settled.is_empty() {
            return None;
        }
    }
    let current = Turn {
        id: "turn-now",
        prompt: &live.prompt,
        reply,
        room: room(follow.clip(reply).0),
        calls,
        end,
        approvals,
        questions,
        settled,
        current: true,
        marker: marker_of(live, live.marks.now()),
    };
    Some(turn::turn(cx, p, &live.traces, current, reduce_motion))
}

/// The checkpoint a restore under way is putting back.
fn restoring(live: &Live) -> Option<u32> {
    live.restoring_to.filter(|_| live.driver.restoring())
}

/// The marker over a prompt this run sent while the tree matched checkpoint `mark`.
fn marker_of(live: &Live, mark: Option<u32>) -> Option<Marker> {
    marks::marker(
        mark,
        live.driver.session().checkpoints(),
        restoring(live),
        live.driver.can_restore(),
    )
}

/// A restore under way whose checkpoint no prompt on screen carries, such as the start: its
/// marker goes at the foot of the thread, where the restored line will be.
fn restore_at_foot(live: &Live) -> Option<u32> {
    let number = restoring(live)?;
    let drawn = live.marks.shows(number) && marker_of(live, Some(number)).is_some();
    (!drawn).then_some(number)
}

/// What the callout under a prompt that could not start says: that it failed, then why.
fn launch_failed(message: &str) -> String {
    let why = message.trim();
    if why.is_empty() {
        return "The session could not start.".to_string();
    }
    format!("The session could not start. {}", stopped(why))
}

/// What the core said when the working tree last went back to a checkpoint. The thread draws it
/// as a settled line rather than a callout.
fn restored(notices: &[Notice]) -> Option<String> {
    notices
        .iter()
        .rfind(|n| n.kind == RESTORE_NOTICE)
        .map(|n| n.message.clone())
}

/// The notices the thread draws as callouts: all but the restore's.
fn other_notices(notices: &[Notice]) -> Vec<Notice> {
    notices
        .iter()
        .filter(|n| n.kind != RESTORE_NOTICE)
        .cloned()
        .collect()
}

/// How much of the current reply's last stretch is drawn, given the part `follow` keeps on
/// screen: never less than a past reply gets, and all of a held start while the person reads.
fn room(shown: &str) -> usize {
    shown.chars().count().max(SHOWN_CHARS)
}

fn hidden_note(hidden: usize) -> String {
    if hidden == 1 {
        "1 earlier turn is not shown.".to_string()
    } else {
        format!("{hidden} earlier turns are not shown.")
    }
}

fn working(p: Palette, text: &'static str) -> Div {
    in_flight(p, MD, text).text_sm()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notice(kind: &str, message: &str) -> Notice {
        Notice {
            kind: kind.to_string(),
            message: message.to_string(),
        }
    }

    #[test]
    fn the_hidden_note_counts_turns() {
        assert_eq!(hidden_note(1), "1 earlier turn is not shown.");
        assert_eq!(hidden_note(3), "3 earlier turns are not shown.");
    }

    #[test]
    fn the_current_reply_gets_the_room_of_a_held_start_and_never_less_than_a_past_one() {
        assert_eq!(
            room("short"),
            SHOWN_CHARS,
            "following: what a past reply gets"
        );
        let held = "é".repeat(SHOWN_CHARS + 700);
        assert_eq!(
            room(&held),
            SHOWN_CHARS + 700,
            "reading: all of the held start"
        );
    }

    #[test]
    fn a_launch_failure_says_it_could_not_start_then_why() {
        assert_eq!(
            launch_failed("omp was not found on PATH"),
            "The session could not start. omp was not found on PATH."
        );
        assert_eq!(
            launch_failed("The runner exited.\n"),
            "The session could not start. The runner exited."
        );
        assert_eq!(launch_failed(" "), "The session could not start.");
    }

    #[test]
    fn the_restore_notice_becomes_the_restored_line_and_the_rest_stay_callouts() {
        let config = notice("omp_config", "The repository carries its own omp config.");
        let back = notice(RESTORE_NOTICE, "The working tree is back at checkpoint 2.");
        let notices = [config.clone(), back];
        assert_eq!(
            restored(&notices).as_deref(),
            Some("The working tree is back at checkpoint 2.")
        );
        assert_eq!(other_notices(&notices), std::slice::from_ref(&config));

        assert_eq!(restored(std::slice::from_ref(&config)), None);
        assert_eq!(other_notices(&[]), []);
    }
}
