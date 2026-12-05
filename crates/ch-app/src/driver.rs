//! One session's traffic with its runner, kept out of the window so it can be tested.
//!
//! The driver owns the [`Link`] and the [`Session`] reducer. Every frame the app writes goes
//! through a method here, which sends it, adds it to the transcript and reports it to the
//! reducer, in that order and only once the link took it.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::time::{SystemTime, UNIX_EPOCH};

use ch_core::{
    ApprovalDecision, ApprovalRequest, ClientAction, ContextMeter, ContextState, QuestionAnswer,
    QuestionRequest, STATS_COMMAND, Session, SessionState, Transcript, Usage, redact_secrets,
    run_ended,
};
use ch_protocol::runner::{
    ClientFrame, LandRequest, RunnerFrame, RunnerLine, SECRET_SCAN_PROTOCOL, StartSession,
};
use serde_json::{Value, json};

use crate::link::{Link, LinkEvent};

mod ask_dialog;
mod checkpoints;
mod cost;
mod first_reply;
mod history;
mod restore;

pub use cost::CapReached;
#[cfg(test)]
pub use first_reply::FIRST_REPLY_MS;
use history::Earlier;
pub use history::EarlierTurns;

/// `rpc-ui` is `rpc` with omp's tool UI on, so a tool such as `ask` can send dialogs and notices.
/// Tool approvals come as they do under `rpc` (omp's rpc.md, Extension UI Sub-Protocol).
const OMP_ARGS: [&str; 2] = ["--mode", "rpc-ui"];
const PUMP_LIMIT: usize = 256;
const LOG_LIMIT: usize = 200;
const RECORD_LIMIT: usize = 50_000;
/// omp dialogs that wait for an answer the app has no screen for. omp reads a cancel as no.
/// omp 18.13.1 has no `form` dialog at all: it first appears in omp 19.1.0's RPC types.
const UNANSWERABLE_DIALOGS: &[&str] = &["form"];
/// The dialogs the question card or the approval card can show, when the frame is well formed.
const SHOWN_DIALOGS: &[&str] = &["select", "confirm", "input", "editor", "ask"];
/// How much of an unknown request id a log line repeats.
const SHOWN_ID_CHARS: usize = 40;
/// How long a land waits for a diff once omp has stopped. The runner refuses a land while a
/// diff runs, so a diff that never answers ends in that refusal, not in a land that waits for
/// good.
///
/// This and [`DIFF_OVERDUE_MS`] count wall-clock time, so a machine that sleeps past either
/// sends the held land or notes the diff on its first pump after waking. A clock set back only
/// makes the wait longer.
const DIFF_WAIT_MS: u64 = 15_000;
/// How long a diff may go unanswered before the log says so. The runner's git call has no
/// time limit of its own, and an open diff keeps restore off.
const DIFF_OVERDUE_MS: u64 = 120_000;

pub fn epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

/// Where omp is in its life, as far as this side knows.
#[derive(Clone, Copy, PartialEq, Eq)]
enum OmpState {
    Running,
    StopSent,
    Ended,
}

/// A land asked for before the runner would take it.
struct QueuedLand {
    request: LandRequest,
    /// When the land, with omp already stopped, started waiting on a diff.
    diff_wait_from: Option<u64>,
}

/// A request sent to the runner that its reply must name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Request {
    Verify,
    /// The full diff from the base to the working tree.
    Diff,
    /// A diff between checkpoints, whose reply must echo the same range.
    TurnDiff {
        from: u32,
        to: Option<u32>,
    },
    Checkpoint,
    Restore,
    Stop,
    Land,
}

impl Request {
    fn label(self) -> &'static str {
        match self {
            Self::Verify => "verify",
            Self::Diff | Self::TurnDiff { .. } => "diff",
            Self::Checkpoint => "checkpoint",
            Self::Restore => "restore",
            Self::Stop => "stop",
            Self::Land => "land",
        }
    }

    /// The request a diff reply answers, by the range it echoes.
    fn for_diff(from: Option<u32>, to: Option<u32>) -> Self {
        match (from, to) {
            (None, None) => Self::Diff,
            (from, to) => Self::TurnDiff {
                from: from.unwrap_or(0),
                to,
            },
        }
    }
}

/// Why the runner keeps land off when nothing else would.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunnerBlock {
    /// Its hello named a protocol older than the secret scan.
    Outdated,
    /// It never said hello, or said it in a shape this app cannot read.
    Silent,
}

pub struct Driver {
    link: Link,
    session: Session,
    transcript: Transcript,
    records: Vec<String>,
    records_dropped: bool,
    log: VecDeque<String>,
    clock: fn() -> u64,
    next_id: u64,
    /// Requests the runner has not answered yet, by id.
    open: HashMap<String, Request>,
    /// When each open diff was sent, until it is answered or reported overdue.
    diff_sent_at: HashMap<String, u64>,
    queued_prompt: Option<String>,
    queued_land: Option<QueuedLand>,
    land_in_flight: bool,
    omp: OmpState,
    closed: bool,
    usage: Usage,
    context: ContextMeter,
    earlier: Earlier,
    omp_session_file: Option<String>,
    saves: checkpoints::Saves,
    rewind: restore::Rewind,
    first_reply: first_reply::FirstReply,
    /// The protocol the runner announced in its first hello. A later hello changes nothing.
    runner_protocol: Option<u32>,
    /// The cost cap, in cents, the session reached and is held at.
    cap_hit: Option<u32>,
    marks: Vec<ch_core::LedgerMark>,
}

impl Driver {
    pub fn new(link: Link, clock: fn() -> u64) -> Self {
        Self {
            link,
            session: Session::new(),
            transcript: Transcript::new(),
            records: Vec::new(),
            records_dropped: false,
            log: VecDeque::new(),
            clock,
            next_id: 0,
            open: HashMap::new(),
            diff_sent_at: HashMap::new(),
            queued_prompt: None,
            queued_land: None,
            land_in_flight: false,
            omp: OmpState::Running,
            closed: false,
            usage: Usage::default(),
            context: ContextMeter::default(),
            earlier: Earlier::Off,
            omp_session_file: None,
            saves: checkpoints::Saves::default(),
            rewind: restore::Rewind::default(),
            first_reply: first_reply::FirstReply::default(),
            runner_protocol: None,
            cap_hit: None,
            marks: Vec::new(),
        }
    }

    /// Tokens and cost per model turn so far.
    pub fn usage(&self) -> &Usage {
        &self.usage
    }

    /// How full omp's context window was at its last answer.
    pub fn context(&self) -> ContextState {
        self.context.state()
    }

    pub fn session(&self) -> &Session {
        &self.session
    }

    /// Runner stderr and stream problems, oldest first, with secrets masked.
    pub fn log(&self) -> impl Iterator<Item = &str> {
        self.log.iter().map(String::as_str)
    }

    /// The runner's output has ended. Nothing sent from now on reaches it.
    pub fn closed(&self) -> bool {
        self.closed
    }

    /// A stop or land was asked for and omp has not ended yet.
    pub fn stopping(&self) -> bool {
        let asked = self.omp == OmpState::StopSent || self.queued_land.is_some();
        asked && self.omp != OmpState::Ended && !self.closed
    }

    /// A land is waiting for omp to stop or for a diff to finish, or was sent and has no answer
    /// yet.
    pub fn landing(&self) -> bool {
        self.queued_land.is_some() || self.land_in_flight
    }

    /// Whether a prompt sent now would start a run. A restore or the save of the last run
    /// must finish first, or the agent would work on a tree that is about to change.
    pub fn can_prompt(&self) -> bool {
        self.cap_hit.is_none() && self.ready_for_prompt()
    }

    /// Whether a prompt could go out if the session were not held at its cost cap.
    fn ready_for_prompt(&self) -> bool {
        if self.closed || self.omp != OmpState::Running || self.loading_history() {
            return false;
        }
        if self.restoring() || self.saving_checkpoint() {
            return false;
        }
        match self.session.state() {
            SessionState::Idle | SessionState::NeedsReview => true,
            SessionState::Failed => self.session.failure().is_some_and(|f| f.stage == "prompt"),
            _ => false,
        }
    }

    /// Whether verify, diff and land can be asked for.
    pub fn can_review(&self) -> bool {
        !self.closed
            && matches!(
                self.session.state(),
                SessionState::NeedsReview | SessionState::Idle
            )
            && !self.landing()
            && !self.restoring()
    }

    /// Whether a land can go out now: once the work is ready for review, and again after a land
    /// that failed, since a rejected push is fixed by changing settings and trying again. Only
    /// through a runner that announced the secret scan; one that never said hello is refused too.
    pub fn can_land(&self) -> bool {
        self.runner_protocol
            .is_some_and(|protocol| protocol >= SECRET_SCAN_PROTOCOL)
            && self.land_ready()
    }

    /// Why the runner alone keeps land off. Silence is reported only once everything else would
    /// allow a land: the hello comes before omp is ready, so until then it may still be on its way.
    pub fn runner_block(&self) -> Option<RunnerBlock> {
        match self.runner_protocol {
            Some(protocol) if protocol < SECRET_SCAN_PROTOCOL => Some(RunnerBlock::Outdated),
            Some(_) => None,
            None => self.land_ready().then_some(RunnerBlock::Silent),
        }
    }

    fn land_ready(&self) -> bool {
        if self.closed || self.landing() || self.restoring() {
            return false;
        }
        match self.session.state() {
            SessionState::NeedsReview | SessionState::Idle => true,
            SessionState::Failed => self.session.failure().is_some_and(|f| f.stage == "land"),
            _ => false,
        }
    }

    /// Starts omp. `prompt` is sent as soon as omp says it is ready.
    pub fn start(
        &mut self,
        session: &str,
        extra_args: Vec<String>,
        env: BTreeMap<String, String>,
        prompt: String,
    ) -> bool {
        let mut omp_args: Vec<String> = OMP_ARGS.iter().map(|s| (*s).to_string()).collect();
        omp_args.extend(extra_args);
        let frame = ClientFrame::Start(StartSession {
            session: session.to_string(),
            omp_args,
            config_overlay: None,
            env,
        });
        let sent = self.send_client(&frame, Some(ClientAction::StartSent));
        if sent && !prompt.trim().is_empty() {
            self.queued_prompt = Some(prompt);
        }
        sent
    }

    pub fn prompt(&mut self, text: &str) -> bool {
        if text.trim().is_empty() || !self.can_prompt() {
            return false;
        }
        let id = self.next_id();
        let sent = self.send_omp(
            &json!({ "id": id, "type": "prompt", "message": text }),
            Some(ClientAction::PromptSent),
        );
        self.rewind.reply_dropped &= !sent;
        sent
    }

    pub fn answer(&mut self, id: &str, decision: ApprovalDecision) -> Result<(), String> {
        let reply = self
            .session
            .pending_approvals()
            .iter()
            .find(|r| r.id() == id)
            .ok_or_else(|| "That approval is no longer open.".to_string())?
            .reply(decision)
            .map_err(|e| e.to_string())?;
        let answered = ClientAction::ApprovalAnswered { id: id.to_string() };
        if self.send_omp(&reply, Some(answered)) {
            Ok(())
        } else {
            Err("The runner is gone, so the answer was not sent.".to_string())
        }
    }

    /// Sends the person's answer to an open question, or a skip. A secret answer goes to omp
    /// as typed and into the transcript masked.
    pub fn answer_question(&mut self, id: &str, answer: &QuestionAnswer) -> Result<(), String> {
        let reply = self
            .session
            .pending_questions()
            .iter()
            .find(|q| q.id() == id)
            .ok_or_else(|| "That question is no longer open.".to_string())?
            .reply(answer)
            .map_err(|e| e.to_string())?;
        let answered = ClientAction::QuestionAnswered { id: id.to_string() };
        if self.send_omp_as(&reply.frame, &reply.record, Some(answered)) {
            Ok(())
        } else {
            Err("The runner is gone, so the answer was not sent.".to_string())
        }
    }

    /// Asks the runner to run `command`. Refused while the agent works, since a check must
    /// measure work that is standing still.
    pub fn verify(&mut self, command: &str) -> bool {
        if !self.can_review() {
            return false;
        }
        let id = self.next_id();
        let frame = ClientFrame::Verify {
            id: id.clone(),
            command: command.to_string(),
            timeout_secs: None,
        };
        self.send_request(id, Request::Verify, &frame, None)
    }

    pub fn diff(&mut self) -> bool {
        let id = self.next_id();
        let frame = ClientFrame::Diff {
            id: id.clone(),
            from: None,
            to: None,
        };
        let asked = ClientAction::DiffSent { id: id.clone() };
        self.send_request(id, Request::Diff, &frame, Some(asked))
    }

    /// Asks the runner to stop omp. True when a stop went out, one is already on its way, or
    /// omp has already ended; false only when the link would not take it.
    pub fn stop(&mut self) -> bool {
        if self.omp != OmpState::Running {
            return true;
        }
        let id = self.next_id();
        let frame = ClientFrame::Stop { id: id.clone() };
        let sent = self.send_request(id, Request::Stop, &frame, Some(ClientAction::StopSent));
        if sent {
            self.omp = OmpState::StopSent;
        }
        sent
    }

    /// Lands the work. The runner refuses a land while omp runs or a diff is being taken, so omp
    /// is stopped first and the land goes out once the runner says it ended and the diff came
    /// back. The request's `id` is replaced when it is sent. Refused unless [`Self::can_land`],
    /// whoever asks.
    pub fn land(&mut self, request: LandRequest) -> bool {
        if !self.can_land() {
            return false;
        }
        if self.omp == OmpState::Ended && !self.diff_open() {
            return self.send_land(request);
        }
        if !self.stop() {
            return false;
        }
        self.queued_land = Some(QueuedLand {
            request,
            diff_wait_from: None,
        });
        true
    }

    /// Folds in what arrived since the last call. Returns whether anything did.
    pub fn pump(&mut self) -> bool {
        let events = self.link.drain(PUMP_LIMIT);
        let changed = !events.is_empty();
        for event in events {
            self.on_event(event);
        }
        self.flush_queued();
        self.page_history();
        self.rewind_tick();
        let noted = self.note_overdue_diffs();
        let wait = if self.closed || self.stopping() {
            None
        } else {
            self.session.reply_wait()
        };
        let late_changed = self.first_reply.update((self.clock)(), wait);
        changed || noted || late_changed
    }

    /// The model has said nothing for [`first_reply::FIRST_REPLY_MS`] since the prompt or omp's last retry.
    pub fn first_reply_late(&self) -> bool {
        self.first_reply.late()
    }

    /// The transcript as JSON lines, secrets removed.
    pub fn transcript(&self) -> String {
        let mut out = self.records.join("\n");
        out.push('\n');
        out
    }

    pub fn close(&mut self) {
        self.link.close_stdin();
    }

    fn on_event(&mut self, event: LinkEvent) {
        match event {
            LinkEvent::Line(line) => self.on_line(&line),
            LinkEvent::Problem(message) => self.note(&message),
            LinkEvent::Stderr(text) => self.note(&text),
            LinkEvent::Closed => {
                self.closed = true;
                self.queued_prompt = None;
                self.queued_land = None;
                self.land_in_flight = false;
                self.note("The runner closed its output.");
            }
        }
    }

    fn on_line(&mut self, line: &RunnerLine) {
        let answered = match line {
            RunnerLine::Runner(frame) => match self.take_request(frame) {
                Ok(answered) => answered,
                Err(problem) => {
                    self.note(&problem);
                    return;
                }
            },
            RunnerLine::Omp(_) => None,
        };
        let record = self.transcript.incoming((self.clock)(), line);
        self.keep(record);
        let before = self.session.state();
        self.session.apply_line(line);
        match line {
            RunnerLine::Runner(RunnerFrame::Stopped { .. } | RunnerFrame::OmpExited { .. }) => {
                self.omp = OmpState::Ended;
                self.queued_prompt = None;
                self.context.omp_ended();
            }
            RunnerLine::Omp(frame) => {
                self.usage.on_omp((self.clock)(), frame);
                if self.context.on_omp(frame) {
                    self.ask_context();
                }
                self.turn_on_ask_dialog(before);
                self.on_resume_frame(frame);
                self.cancel_unanswerable(frame);
                self.on_rewind_frame(frame);
            }
            RunnerLine::Runner(RunnerFrame::Hello { protocol, .. }) => {
                self.runner_protocol.get_or_insert(*protocol);
            }
            RunnerLine::Runner(_) => {}
        }
        self.mark_ledger(line);
        if let (Some(kind), RunnerLine::Runner(frame)) = (answered, line) {
            match kind {
                Request::Land => self.land_in_flight = false,
                Request::Checkpoint | Request::Restore => self.on_checkpoint_answer(kind, frame),
                Request::Stop => self.on_stop_answer(frame),
                Request::Verify | Request::Diff | Request::TurnDiff { .. } => {}
            }
        }
        self.save_after_run(before);
        if run_ended(before, self.session.state()) && !self.closed {
            self.diff();
        }
    }

    /// After a stop the runner could not carry out, it reads nothing more from omp and refuses
    /// any later stop or land, so nothing here waits on that omp any longer. An error from any
    /// other stage means the stop never reached omp, which still runs and can be stopped again.
    fn on_stop_answer(&mut self, frame: &RunnerFrame) {
        let RunnerFrame::Error { stage, .. } = frame else {
            return;
        };
        if stage == "stop" {
            self.omp = OmpState::Ended;
            self.queued_prompt = None;
            self.context.omp_ended();
            if self.queued_land.take().is_some() {
                self.note("The stop failed, so the land was not sent.");
            }
            return;
        }
        if self.omp != OmpState::StopSent {
            return;
        }
        self.omp = OmpState::Running;
        if self.queued_land.take().is_some() {
            self.note(
                "The runner refused the stop and omp is still running, so the land was not sent.",
            );
        }
    }

    /// Notes once for each diff that has gone [`DIFF_OVERDUE_MS`] without an answer, and returns
    /// whether it did. The diff stays open, so an answer that comes late is still shown.
    fn note_overdue_diffs(&mut self) -> bool {
        if self.closed {
            return false;
        }
        let now = (self.clock)();
        let open = &self.open;
        let mut overdue = false;
        self.diff_sent_at.retain(|id, sent_at| {
            if !open.contains_key(id) {
                return false;
            }
            let late = now.saturating_sub(*sent_at) >= DIFF_OVERDUE_MS;
            overdue |= late;
            !late
        });
        if overdue {
            self.note(
                "A diff has had no answer for two minutes. Restore stays off until it answers, \
                 and the runner refuses a land while it runs.",
            );
        }
        overdue
    }

    /// Whether a diff of either kind has no answer yet.
    fn diff_open(&self) -> bool {
        self.open
            .values()
            .any(|kind| matches!(kind, Request::Diff | Request::TurnDiff { .. }))
    }

    /// Takes the request a runner reply answers off the open list. A reply that names no open
    /// request of its kind is refused, and the request it names stays open for the real answer.
    /// An error answers whatever request it names, since a malformed request comes back as a
    /// protocol error.
    fn take_request(&mut self, frame: &RunnerFrame) -> Result<Option<Request>, String> {
        let (id, expected) = match frame {
            RunnerFrame::Evidence(evidence) => (&evidence.id, Some(Request::Verify)),
            RunnerFrame::DiffResult { id, from, to, .. } => {
                (id, Some(Request::for_diff(*from, *to)))
            }
            // A restore saves the tree it replaces first, under its own id, and stays open
            // until its `ch_restored` or error.
            RunnerFrame::Checkpointed { id, .. }
                if self.open.get(id) == Some(&Request::Restore) =>
            {
                return Ok(None);
            }
            RunnerFrame::Checkpointed { id, .. } => (id, Some(Request::Checkpoint)),
            RunnerFrame::Restored { id, .. } => (id, Some(Request::Restore)),
            RunnerFrame::Stopped { id, .. } => (id, Some(Request::Stop)),
            RunnerFrame::Landed { id, .. } => (id, Some(Request::Land)),
            RunnerFrame::Error { id: Some(id), .. } => (id, None),
            RunnerFrame::Hello { .. }
            | RunnerFrame::Notice { .. }
            | RunnerFrame::Checkpoints { .. }
            | RunnerFrame::OmpExited { .. }
            | RunnerFrame::Error { id: None, .. } => return Ok(None),
        };
        match self.open.get(id) {
            Some(open) if expected.is_none_or(|kind| kind == *open) => Ok(self.open.remove(id)),
            _ => {
                let kind = expected.map_or("error", Request::label);
                let shown: String = id.chars().take(SHOWN_ID_CHARS).collect();
                Err(format!(
                    "Dropped a {kind} reply for request {shown:?}, which is not an open {kind} request."
                ))
            }
        }
    }

    fn cancel_unanswerable(&mut self, frame: &Value) {
        if frame.get("type").and_then(Value::as_str) != Some("extension_ui_request") {
            return;
        }
        let Some(method) = frame.get("method").and_then(Value::as_str) else {
            return;
        };
        let Some(id) = frame.get("id").and_then(Value::as_str) else {
            return;
        };
        // A dialog the cards cannot read (no options, no title) has no screen either, and omp
        // would wait on it.
        let unanswerable = UNANSWERABLE_DIALOGS.contains(&method)
            || (SHOWN_DIALOGS.contains(&method)
                && ApprovalRequest::parse(frame).is_none()
                && QuestionRequest::parse(frame).is_none());
        if !unanswerable {
            return;
        }
        let reply = json!({ "type": "extension_ui_response", "id": id, "cancelled": true });
        if !self.send_omp(&reply, None) {
            return;
        }
        // omp reads a cancelled `ask` as the person skipping, and stops the run.
        if method == "ask" {
            self.note(
                "omp asked questions C-Harness could not read. They were skipped, which stops the agent's run.",
            );
        } else {
            self.note(&format!(
                "omp asked for a {method} dialog, which C-Harness cannot show yet. It was answered no."
            ));
        }
    }

    fn flush_queued(&mut self) {
        if self.closed {
            return;
        }
        match self.session.state() {
            SessionState::Idle => {
                if let Some(prompt) = self.queued_prompt.take() {
                    self.prompt(&prompt);
                }
            }
            SessionState::Failed => self.queued_prompt = None,
            _ => {}
        }
        self.flush_queued_land();
    }

    /// Sends a queued land once omp has ended and no diff is being taken, or once the diff has
    /// had [`DIFF_WAIT_MS`].
    fn flush_queued_land(&mut self) {
        if self.omp != OmpState::Ended {
            return;
        }
        let now = (self.clock)();
        let diff_open = self.diff_open();
        let Some(queued) = self.queued_land.as_mut() else {
            return;
        };
        if diff_open {
            let from = *queued.diff_wait_from.get_or_insert(now);
            if now.saturating_sub(from) < DIFF_WAIT_MS {
                return;
            }
        }
        if let Some(queued) = self.queued_land.take()
            && !self.send_land(queued.request)
        {
            self.note("The runner is gone, so the land was not sent.");
        }
    }

    fn send_land(&mut self, mut request: LandRequest) -> bool {
        let id = self.next_id();
        request.id.clone_from(&id);
        let frame = ClientFrame::Land(request);
        let sent = self.send_request(id, Request::Land, &frame, Some(ClientAction::LandSent));
        self.land_in_flight |= sent;
        sent
    }

    /// Sends a request whose reply must carry `id`, and opens it once the link took it.
    fn send_request(
        &mut self,
        id: String,
        kind: Request,
        frame: &ClientFrame,
        action: Option<ClientAction>,
    ) -> bool {
        let sent = self.send_client(frame, action);
        if sent {
            if matches!(kind, Request::Diff | Request::TurnDiff { .. }) {
                self.diff_sent_at.insert(id.clone(), (self.clock)());
            }
            self.open.insert(id, kind);
        }
        sent
    }

    /// Asks omp how full its context is. The answer is read in `ContextMeter::on_omp`.
    fn ask_context(&mut self) {
        if self.closed || self.omp != OmpState::Running {
            return;
        }
        let frame = json!({ "id": self.next_id(), "type": STATS_COMMAND });
        self.send_omp(&frame, None);
    }

    fn send_client(&mut self, frame: &ClientFrame, action: Option<ClientAction>) -> bool {
        let Ok(value) = serde_json::to_value(frame) else {
            return false;
        };
        self.send_omp(&value, action)
    }

    fn send_omp(&mut self, frame: &Value, action: Option<ClientAction>) -> bool {
        self.send_omp_as(frame, frame, action)
    }

    /// Sends `frame` but keeps `record` in the transcript, for a frame that carries a secret.
    fn send_omp_as(&mut self, frame: &Value, record: &Value, action: Option<ClientAction>) -> bool {
        if !self.link.send(frame.to_string()) {
            return false;
        }
        let record = self.transcript.outgoing((self.clock)(), record);
        self.keep(record);
        if let Some(action) = action {
            self.session.apply_action(&action);
        }
        true
    }

    fn keep(&mut self, record: Option<String>) {
        let Some(record) = record else { return };
        if self.records.len() < RECORD_LIMIT {
            self.records.push(record);
        } else if !self.records_dropped {
            self.records_dropped = true;
            self.note("The transcript is full. Later frames are not recorded.");
        }
    }

    fn note(&mut self, text: &str) {
        if self.log.len() == LOG_LIMIT {
            self.log.pop_front();
        }
        self.log.push_back(redact_secrets(text));
    }

    fn next_id(&mut self) -> String {
        self.next_id += 1;
        format!("req_{}", self.next_id)
    }
}

/// The test rig is shared with the session screen's tests, which run its tick against a real
/// driver.
#[cfg(test)]
pub(crate) mod tests;
