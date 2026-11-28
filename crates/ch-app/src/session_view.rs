//! The session screen: the prompt, the run as it streams in, the approvals the agent is holding,
//! and the review panel that ends in a pull request.

mod anchor;
mod answers;
mod composer;
mod exit;
pub(crate) mod finished;
mod follow;
mod header;
mod leftovers;
mod marks;
mod now;
mod resume;
mod review;
mod thread;
mod trace;
mod turn;
mod waiting;

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Duration;

use ch_core::{ApprovalDecision, SessionState};
use ch_ui::tokens::layout;
use ch_ui::{Palette, Status};
use ch_vault::{SecretName, Vault};
use gpui_kit::base::input::{InputEvent, TextareaState};
use gpui_kit::{
    AnyWindowHandle, AppContext, ClickEvent, Context, Div, Entity, EventEmitter,
    InteractiveElement, IntoElement, ParentElement, Render, Styled, Subscription, Task, Window,
    div, px,
};

use crate::assets::Icon;
use crate::composer_card;
use crate::driver::{self, Driver};
use crate::inspector::{self, TAB_LABELS, Tab};
use crate::launch::{self, Launched, Resumed, Runner};
use crate::ledger::Ledger;
use crate::seg::{Picked, Segmented};
use crate::settings::{self, Problem, Settings};
use crate::view_model::{
    Place, SidebarRow, checklist, diff_totals, land_request, live_title, row_status, row_time,
    session_id, session_started_secs, session_title, transcript_file_name,
};
use crate::widgets::{Tone, banner, icon_button};
use leftovers::Leftovers;

const TICK: Duration = Duration::from_millis(50);
/// The sidebar key of a session that failed to launch before it had an id.
const UNNAMED_ROW: &str = "launch-failed";
/// The side padding of the thread and the dock, as `px_6` draws it, so a narrow window keeps
/// some room at the edges.
const CONTENT_GUTTER: f32 = 24.0;
/// The outer width of the thread and the dock. Sizes include padding, so the column inside the
/// gutters stops at the board's 720 px.
const CONTENT_WIDTH: f32 = layout::THREAD_MAX + 2.0 * CONTENT_GUTTER;
/// The key context the session's own keys, such as Esc to stop a run, are bound in.
pub const KEY_CONTEXT: &str = "SessionView";

/// Asks the shell to show the settings screen.
pub struct OpenSettings;

enum Phase {
    Empty,
    Launching {
        session: String,
        prompt: String,
        place: Place,
        rx: Receiver<Result<Launched, String>>,
    },
    /// A leftover session is starting again in its worktree.
    Resuming {
        session: String,
        place: Place,
        rx: Receiver<Result<Resumed, String>>,
    },
    Live(Box<Live>),
    LaunchFailed {
        prompt: String,
        message: String,
    },
}

struct Live {
    session: String,
    driver: Driver,
    runner: Option<Runner>,
    version: String,
    place: Place,
    worktree: Option<PathBuf>,
    first_prompt: String,
    /// Earlier prompts and the full reply each one got.
    turns: Vec<(String, String)>,
    prompt: String,
    ledger: Ledger,
    /// Turns of a resumed conversation too old to show.
    hidden: usize,
    /// The omp session file last saved to the session record.
    noted_file: Option<String>,
    /// Whether the session was waiting for an answer at the last tick.
    waiting: bool,
    /// The person stopped the turn on screen; cleared when the next prompt goes out.
    stopped: bool,
    /// The tool calls of the turns this run finished, and which traces the person folded.
    traces: trace::Traces,
    /// The checkpoint each prompt this run sent can rewind to.
    marks: marks::Marks,
    /// The lines approvals left once they stopped waiting.
    answers: answers::Answers,
    /// The checkpoint the latest restore asked for, so its marker can say it is under way.
    restoring_to: Option<u32>,
    finished: finished::Run,
}

pub struct SessionView {
    palette: Palette,
    settings: Settings,
    phase: Phase,
    prompt: Entity<TextareaState>,
    message: Option<Result<String, String>>,
    review_open: bool,
    /// The inspector's tabs, and the pane they picked.
    tabs: Entity<Segmented>,
    tab: Tab,
    /// The Changes tab's cards for the last diff, read once.
    parsed: inspector::Parsed,
    leftovers: Leftovers,
    follow: follow::Follow,
    /// Seconds since the Unix epoch at the last tick, so times on screen move on with the clock.
    second: u64,
    /// Asked whether it has focus when a run finishes.
    window: AnyWindowHandle,
    _ticker: Task<()>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<OpenSettings> for SessionView {}

fn list(problems: &[Problem]) -> String {
    problems
        .iter()
        .map(|p| p.message.as_str())
        .collect::<Vec<_>>()
        .join(" ")
}

const FINISH_SETTINGS: &str = "Finish Settings first.";

fn finish_settings(problems: &[Problem]) -> String {
    format!("{FINISH_SETTINGS} {}", list(problems))
}

/// The banner once Settings change. Only the one about Settings follows them: the others are
/// about the session, such as a stop at the cost cap, and stay until dismissed.
fn banner_after_settings(
    banner: Option<Result<String, String>>,
    problems: &[Problem],
) -> Option<Result<String, String>> {
    match banner {
        Some(Err(text)) if text.starts_with(FINISH_SETTINGS) => {
            (!problems.is_empty()).then(|| Err(finish_settings(problems)))
        }
        other => other,
    }
}

pub(crate) fn is_working(state: SessionState) -> bool {
    matches!(
        state,
        SessionState::Starting | SessionState::Running | SessionState::NeedsYou
    )
}

/// Whether a live session can be put away for a new one. A land in flight cannot be dropped,
/// and a working agent has to be stopped first, unless its runner is already gone.
fn may_start_new(closed: bool, landing: bool, stopping: bool, state: SessionState) -> bool {
    closed || (!landing && (stopping || !is_working(state)))
}

/// The runner's output ended while the session was still open.
fn disconnected(driver: &Driver) -> bool {
    driver.closed()
        && !matches!(
            driver.session().state(),
            SessionState::Landed | SessionState::Failed
        )
}

/// The turn a new prompt closes, unless it has nothing to show: the first prompt of a
/// resumed session follows no turn of this run.
fn finished_turn(prompt: String, reply: String) -> Option<(String, String)> {
    (!prompt.is_empty() || !reply.is_empty()).then_some((prompt, reply))
}

impl SessionView {
    pub fn new(
        settings: Settings,
        palette: Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let prompt = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(composer_card::DESCRIBE)
                .auto_grow(2, 8)
                .submit_on_enter(true)
        });
        let mut subscriptions = vec![cx.subscribe_in(&prompt, window, Self::on_prompt_event)];
        subscriptions.extend(exit::save_on_exit(cx));
        let tabs =
            cx.new(|cx| Segmented::new("inspector-tabs", "Inspector", TAB_LABELS, palette, cx));
        subscriptions.push(cx.subscribe(&tabs, |this, _, event: &Picked, cx| {
            if let Some(tab) = Tab::at(event.0) {
                this.tab = tab;
                cx.notify();
            }
        }));
        let ticker = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                if this.update(cx, Self::tick).is_err() {
                    break;
                }
            }
        });
        let leftovers = Leftovers::scanning(launch::leftovers(&settings));
        Self {
            palette,
            settings,
            phase: Phase::Empty,
            prompt,
            message: None,
            review_open: true,
            tabs,
            tab: Tab::default(),
            parsed: inspector::Parsed::default(),
            leftovers,
            follow: follow::Follow::new(cx),
            second: driver::epoch_ms() / 1_000,
            window: window.window_handle(),
            _ticker: ticker,
            _subscriptions: subscriptions,
        }
    }

    pub fn set_palette(&mut self, palette: Palette, cx: &mut Context<Self>) {
        self.palette = palette;
        self.tabs
            .update(cx, |tabs, cx| tabs.set_palette(palette, cx));
        cx.notify();
    }

    pub fn set_settings(&mut self, settings: Settings, cx: &mut Context<Self>) {
        // Another repository may have its own leftovers.
        if settings.repo.trim() != self.settings.repo.trim() {
            self.leftovers = Leftovers::scanning(launch::leftovers(&settings));
        }
        self.settings = settings;
        self.message = banner_after_settings(self.message.take(), &self.settings.problems());
        cx.notify();
    }

    /// What the inbox counts this session as, or `None` when there is no session.
    pub fn state(&self) -> Option<SessionState> {
        match &self.phase {
            Phase::Empty => None,
            Phase::Launching { .. } | Phase::Resuming { .. } => Some(SessionState::Starting),
            Phase::Live(live) => Some(live.driver.session().state()),
            Phase::LaunchFailed { .. } => Some(SessionState::Failed),
        }
    }

    /// The open session's id, once it has one.
    fn session_id(&self) -> Option<&str> {
        match &self.phase {
            Phase::Launching { session, .. } | Phase::Resuming { session, .. } => Some(session),
            Phase::Live(live) => Some(&live.session),
            Phase::Empty | Phase::LaunchFailed { .. } => None,
        }
    }

    /// What the header and the sidebar call the open session.
    pub fn title(&self) -> String {
        match &self.phase {
            Phase::Empty => "New session".to_string(),
            Phase::Launching { prompt, .. } | Phase::LaunchFailed { prompt, .. } => {
                session_title(prompt)
            }
            Phase::Resuming { .. } => "Resuming a session".to_string(),
            Phase::Live(live) => live_title(&live.first_prompt),
        }
    }

    /// The open session as the sidebar lists it, or `None` when there is none. Its time is how
    /// long it has been going; a launch that failed before it had an id shows none.
    fn open_row(&self, now_secs: u64) -> Option<SidebarRow> {
        let state = self.state()?;
        let (failure, files) = match &self.phase {
            Phase::Live(live) => {
                let session = live.driver.session();
                (
                    session.failure().map(|f| f.kind),
                    session
                        .current_diff()
                        .and_then(|diff| diff_totals(&diff.stat))
                        .map(|totals| totals.files),
                )
            }
            _ => (None, None),
        };
        let (state, detail) = row_status(state, failure, self.disconnected(), files);
        let id = self.session_id();
        Some(SidebarRow {
            key: id.unwrap_or(UNNAMED_ROW).to_string(),
            state,
            title: self.title(),
            subtitle: format!("{} · {detail}", self.place().0.repo),
            meta: id
                .and_then(session_started_secs)
                .map(|started| row_time(now_secs.saturating_sub(started))),
            open: true,
        })
    }

    /// Every session the sidebar lists: the open one first, then the ones left over from before
    /// that were waiting for an answer when they stopped.
    pub fn sidebar_rows(&self, now_secs: u64) -> Vec<SidebarRow> {
        let open = self.open_row(now_secs);
        let open_key = open.as_ref().map(|row| row.key.clone());
        let left = self
            .leftovers
            .waiting_rows(now_secs)
            .into_iter()
            .filter(|row| Some(&row.key) != open_key.as_ref());
        open.into_iter().chain(left).collect()
    }

    /// Whether the search for sessions left over from before is still running.
    pub fn is_scanning(&self) -> bool {
        self.leftovers.is_scanning()
    }

    /// Takes the time at this tick. True when a time on screen changes with it: the sidebar's
    /// rows count seconds, and the leftovers card counts minutes.
    fn clock_moved(&mut self, second: u64) -> bool {
        let before = std::mem::replace(&mut self.second, second);
        if second == before {
            return false;
        }
        let listed = self.state().is_some() || self.leftovers.has_waiting();
        listed || second / 60 != before / 60
    }

    /// Whether Settings still has something to fill in before a session can start.
    pub fn needs_setup(&self) -> bool {
        !self.settings.problems().is_empty()
    }

    /// Whether "New session" may put the current one away right now.
    pub fn can_start_new(&self) -> bool {
        match &self.phase {
            Phase::Empty | Phase::LaunchFailed { .. } => true,
            Phase::Launching { .. } | Phase::Resuming { .. } => false,
            Phase::Live(live) => {
                let d = &live.driver;
                may_start_new(d.closed(), d.landing(), d.stopping(), d.session().state())
            }
        }
    }

    pub fn new_session(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_start_new() {
            return;
        }
        self.close_session(cx);
        self.prompt.update(cx, |state, cx| state.focus(window, cx));
    }

    fn toggle_review(&mut self, cx: &mut Context<Self>) {
        self.review_open = !self.review_open;
        cx.notify();
    }

    /// Mod+I: opens or closes the inspector, which only a live session has.
    pub(crate) fn toggle_inspector(&mut self, cx: &mut Context<Self>) {
        if matches!(self.phase, Phase::Live(_)) {
            self.toggle_review(cx);
        }
    }

    fn disconnected(&self) -> bool {
        let Phase::Live(live) = &self.phase else {
            return false;
        };
        disconnected(&live.driver)
    }

    fn tick(&mut self, cx: &mut Context<Self>) {
        let changed = match &mut self.phase {
            Phase::Launching { .. } => self.poll_launch(),
            Phase::Resuming { .. } => self.poll_resume(),
            Phase::Live(live) => {
                self.follow.hold(live.driver.reply());
                let before = follow::Shown::of(&live.driver, live.hidden);
                let (finished, pumped) = live.finished.read_frames(&mut live.driver);
                live.finished = finished;
                let caught_up = live.catch_up();
                let spot = answers::Spot::after(live.driver.reply(), live.driver.run_tool_calls());
                let settled = live
                    .answers
                    .sync(live.driver.session().withdrawn_approvals(), spot);
                let capped = live
                    .driver
                    .enforce_cost_cap(self.settings.cost_cap_cents)
                    .map(crate::view_model::cap_stopped);
                let after = follow::Shown::of(&live.driver, live.hidden);
                self.follow.saw(before, after);
                if caught_up.replaced {
                    self.follow.reset();
                }
                let problems: Vec<String> = [
                    live.ledger.sync(live.driver.usage().rows()),
                    live.ledger.sync_marks(live.driver.marks()),
                    caught_up.problem,
                    capped,
                ]
                .into_iter()
                .flatten()
                .collect();
                if problems.is_empty() {
                    pumped || settled || caught_up.changed
                } else {
                    self.message = Some(Err(problems.join(" ")));
                    true
                }
            }
            Phase::Empty | Phase::LaunchFailed { .. } => false,
        };
        let waiting = self.track_waiting(cx);
        self.track_finished(cx);
        let swept = self.leftovers.poll();
        let clock = self.clock_moved(driver::epoch_ms() / 1_000);
        if changed || waiting || swept || clock {
            cx.notify();
        }
    }

    fn poll_launch(&mut self) -> bool {
        let Phase::Launching { rx, .. } = &self.phase else {
            return false;
        };
        let result = match rx.try_recv() {
            Err(TryRecvError::Empty) => return false,
            Ok(result) => result,
            Err(TryRecvError::Disconnected) => {
                Err("The launch stopped without saying why.".to_string())
            }
        };
        let Phase::Launching {
            session,
            prompt,
            place,
            ..
        } = std::mem::replace(&mut self.phase, Phase::Empty)
        else {
            return false;
        };
        self.phase = match result {
            Ok(launched) => self.go_live(session, prompt, place, launched),
            Err(message) => Phase::LaunchFailed { prompt, message },
        };
        self.follow.reset();
        true
    }

    fn go_live(&self, session: String, prompt: String, place: Place, launched: Launched) -> Phase {
        let Launched {
            link,
            runner,
            runner_version,
            env,
        } = launched;
        let mut driver = Driver::new(link, driver::epoch_ms);
        if !driver.start(&session, self.settings.omp_args(), env, prompt.clone()) {
            runner.retire(false);
            return Phase::LaunchFailed {
                prompt,
                message: "The runner exited before the session could start.".to_string(),
            };
        }
        let answers = answers::Answers::new(driver.session().withdrawn_approvals());
        Phase::Live(Box::new(Live {
            place,
            worktree: runner.worktree(),
            ledger: Ledger::new(settings::usage_dir().as_deref(), &session),
            session,
            driver,
            runner: Some(runner),
            version: runner_version,
            first_prompt: prompt.clone(),
            turns: Vec::new(),
            prompt,
            hidden: 0,
            noted_file: None,
            waiting: false,
            stopped: false,
            traces: trace::Traces::default(),
            marks: marks::Marks::default(),
            answers,
            restoring_to: None,
            finished: finished::Run::default(),
        }))
    }

    fn on_prompt_event(
        &mut self,
        _: &Entity<TextareaState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::PressEnter { shift: false, .. } => self.submit(window, cx),
            // The send button, the tray and the frame follow the draft and the focus.
            InputEvent::Change | InputEvent::Focus | InputEvent::Blur => cx.notify(),
            InputEvent::PressEnter { .. } => {}
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.prompt.read(cx).value().trim().to_string();
        if text.is_empty() {
            return;
        }
        let accepted = if let Phase::Live(live) = &mut self.phase {
            let previous = live.driver.reply().to_string();
            let calls = live.driver.run_tool_calls().to_vec();
            // Read before the prompt goes out, which starts a run that may touch the tree.
            let tree_at = live.driver.session().tree_at();
            let sent = live.driver.prompt(&text);
            if sent {
                if live.first_prompt.is_empty() {
                    live.first_prompt.clone_from(&text);
                }
                let earlier = std::mem::replace(&mut live.prompt, text);
                let lines = live.answers.take_now();
                if let Some(turn) = finished_turn(earlier, previous) {
                    live.turns.push(turn);
                    live.traces.finish_turn(calls);
                    live.marks.finish_turn();
                    live.answers.finish_turn(lines);
                }
                live.marks.sent(tree_at);
                live.stopped = false;
            }
            sent
        } else {
            self.launch(text)
        };
        if accepted {
            self.follow.reset();
            self.prompt
                .update(cx, |state, cx| state.set_value("", window, cx));
        }
        cx.notify();
    }

    fn launch(&mut self, prompt: String) -> bool {
        if !matches!(self.phase, Phase::Empty | Phase::LaunchFailed { .. }) {
            return false;
        }
        let problems = self.settings.problems();
        if !problems.is_empty() {
            self.message = Some(Err(finish_settings(&problems)));
            return false;
        }
        let session = session_id(driver::epoch_ms());
        let place = Place::of(&self.settings);
        let rx = launch::spawn(self.settings.clone(), session.clone());
        self.message = None;
        self.phase = Phase::Launching {
            session,
            prompt,
            place,
            rx,
        };
        true
    }

    fn retry(&mut self, cx: &mut Context<Self>) {
        if let Phase::LaunchFailed { prompt, .. } = &self.phase {
            let prompt = prompt.clone();
            self.launch(prompt);
            cx.notify();
        }
    }

    pub fn answer(&mut self, id: &str, decision: ApprovalDecision, cx: &mut Context<Self>) {
        if let Phase::Live(live) = &mut self.phase {
            // Where the reply had got to when the card was answered: the line takes its place.
            let spot = answers::Spot::after(live.driver.reply(), live.driver.run_tool_calls());
            match live.driver.answer(id, decision) {
                Ok(()) => {
                    let at = chrono::Local::now().format("%H:%M").to_string();
                    live.answers.answered(decision, at, spot);
                }
                Err(message) => self.message = Some(Err(message)),
            }
        }
        cx.notify();
    }

    fn verify(&mut self, cx: &mut Context<Self>) {
        let command = self.settings.verify.trim().to_string();
        if let Phase::Live(live) = &mut self.phase
            && !command.is_empty()
            && live.driver.can_review()
            && !live.driver.verify(&command)
        {
            self.message = Some(Err(
                "The runner is gone, so the check did not run.".to_string()
            ));
        }
        cx.notify();
    }

    fn diff(&mut self, cx: &mut Context<Self>) {
        if let Phase::Live(live) = &mut self.phase
            && live.driver.can_review()
            && !live.driver.diff()
        {
            self.message = Some(Err("The runner is gone, so no diff came back.".to_string()));
        }
        cx.notify();
    }

    fn stop(&mut self, cx: &mut Context<Self>) {
        if let Phase::Live(live) = &mut self.phase {
            let working = is_working(live.driver.session().state());
            if live.driver.stop() {
                live.stopped |= working;
            } else {
                self.message = Some(Err(
                    "The runner is gone, so there is nothing to stop.".to_string()
                ));
            }
        }
        cx.notify();
    }

    fn land(&mut self, cx: &mut Context<Self>) {
        self.send_land(None, cx);
    }

    /// Lands past the secret scan, for the tree the person looked at. The runner checks the
    /// tree again and scans anything that changed since.
    fn land_anyway(&mut self, tree: String, cx: &mut Context<Self>) {
        self.send_land(Some(tree), cx);
    }

    fn send_land(&mut self, acknowledged_tree: Option<String>, cx: &mut Context<Self>) {
        self.message = self.try_land(acknowledged_tree).err().map(Err);
        cx.notify();
    }

    fn try_land(&mut self, acknowledged_tree: Option<String>) -> Result<(), String> {
        let Phase::Live(live) = &mut self.phase else {
            return Ok(());
        };
        if !live.driver.can_land() {
            return Ok(());
        }
        // Unfinished Landing settings block here too, through the Pull request row.
        let session = live.driver.session();
        let blocked = checklist(
            &self.settings,
            &live.session,
            &live.first_prompt,
            session.evidence(),
            session.current_diff(),
            session.failure(),
            live.driver.runner_block(),
        )
        .blocked();
        if let Some(reason) = blocked {
            return Err(format!("Land is off. {reason}"));
        }
        let token = Vault::os()
            .get(&SecretName::github())
            .map_err(|e| format!("Could not read the GitHub token from the keychain: {e}"))?
            .ok_or_else(|| "Store a GitHub token in Settings before landing.".to_string())?;
        let request = land_request(
            &self.settings,
            &live.session,
            &live.first_prompt,
            token.expose().to_string(),
            live.driver.session().evidence(),
            acknowledged_tree,
        );
        if live.driver.land(request) {
            Ok(())
        } else {
            Err("The runner is gone, so the land was not sent.".to_string())
        }
    }

    fn export(&mut self, cx: &mut Context<Self>) {
        if let Phase::Live(live) = &self.phase {
            self.message = Some(write_transcript(&live.session, &live.driver.transcript()));
        }
        cx.notify();
    }

    fn close_session(&mut self, cx: &mut Context<Self>) {
        let mut problem = None;
        if let Phase::Live(mut live) = std::mem::replace(&mut self.phase, Phase::Empty) {
            problem = live.leave(cx);
            let Live {
                mut driver, runner, ..
            } = *live;
            let landed = driver.session().state() == SessionState::Landed;
            driver.close();
            if let Some(runner) = runner {
                runner.retire(landed);
            }
        }
        self.message = problem.map(Err);
        cx.notify();
    }

    /// The result of the last action, with a button to put it away.
    fn message_banner(&self, cx: &mut Context<Self>) -> Option<Div> {
        let p = self.palette;
        let shown = match self.message.clone()? {
            Ok(text) => banner(p, p.status(Status::Done), "Done", text),
            Err(text) => banner(p, p.status(Status::Error), "Something needs fixing", text),
        };
        Some(
            div()
                .relative()
                .child(shown.pr_10())
                .child(div().absolute().top_2().right_2().child(
                    icon_button(p, "dismiss", Icon::X, "Dismiss", Tone::Ghost, true).on_click(
                        cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.message = None;
                            cx.notify();
                        }),
                    ),
                )),
        )
    }
}

fn write_transcript(session: &str, text: &str) -> Result<String, String> {
    let dir = settings::transcripts_dir()
        .ok_or_else(|| "This system has no data folder to save the transcript in.".to_string())?;
    let path = dir.join(transcript_file_name(session));
    std::fs::create_dir_all(&dir)
        .and_then(|()| std::fs::write(&path, text))
        .map_err(|e| format!("Could not save the transcript: {e}"))?;
    Ok(format!("Transcript saved to {}", path.display()))
}

impl Render for SessionView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let panel = match &self.phase {
            Phase::Live(live) if self.review_open => Some(self.review_panel(live, cx)),
            _ => None,
        };
        let main = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(self.header(cx))
            .child(self.transcript(cx))
            .child(
                div()
                    .mx_auto()
                    .w_full()
                    .max_w(px(CONTENT_WIDTH))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .px(px(CONTENT_GUTTER))
                    .pb_4()
                    .children(self.message_banner(cx))
                    .child(self.composer(window, cx)),
            );
        div()
            .key_context(KEY_CONTEXT)
            .on_action(cx.listener(Self::on_stop_run))
            .flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(main)
            .children(panel)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn problem_lists_read_as_sentences() {
        let problems = Settings::default().problems();
        assert!(!problems.is_empty(), "{problems:?}");
        let text = list(&problems);
        assert!(text.contains("repository"), "{text}");
    }

    #[test]
    fn saving_settings_keeps_a_banner_about_the_session() {
        let capped = Some(Err("Stopped at your cost cap of $0.29.".to_string()));
        assert_eq!(banner_after_settings(capped.clone(), &[]), capped);
        let saved = Some(Ok("Saved the transcript.".to_string()));
        assert_eq!(banner_after_settings(saved.clone(), &[]), saved);
        assert_eq!(banner_after_settings(None, &[]), None);
    }

    #[test]
    fn the_settings_banner_follows_settings() {
        let problems = Settings {
            runner: String::new(),
            ..Settings::default()
        }
        .problems();
        assert!(problems.len() > 1, "{problems:?}");
        let shown = Some(Err(finish_settings(&problems)));
        assert_eq!(banner_after_settings(shown.clone(), &[]), None, "all fixed");
        let left = &problems[..1];
        assert_eq!(
            banner_after_settings(shown, left),
            Some(Err(finish_settings(left))),
            "one left"
        );
    }

    #[test]
    fn a_working_agent_has_to_stop_before_a_new_session() {
        assert!(!may_start_new(false, false, false, SessionState::Running));
        assert!(!may_start_new(false, false, false, SessionState::NeedsYou));
        assert!(may_start_new(false, false, true, SessionState::Running));
        assert!(may_start_new(
            false,
            false,
            false,
            SessionState::NeedsReview
        ));
        assert!(may_start_new(false, false, false, SessionState::Landed));
    }

    #[test]
    fn a_land_in_flight_keeps_the_session_unless_the_runner_is_gone() {
        assert!(!may_start_new(
            false,
            true,
            false,
            SessionState::NeedsReview
        ));
        assert!(may_start_new(true, true, false, SessionState::NeedsReview));
        assert!(may_start_new(true, false, false, SessionState::Running));
    }

    #[test]
    fn a_turn_with_nothing_in_it_is_not_kept() {
        assert_eq!(finished_turn(String::new(), String::new()), None);
        assert_eq!(
            finished_turn("Fix it".into(), String::new()),
            Some(("Fix it".into(), String::new()))
        );
        assert_eq!(
            finished_turn(String::new(), "Carrying on.".into()),
            Some((String::new(), "Carrying on.".into()))
        );
    }
}
