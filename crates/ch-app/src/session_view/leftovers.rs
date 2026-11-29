//! The local sessions earlier runs left behind, listed on the empty screen so they can be kept
//! or discarded.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};

use ch_core::SessionState;
use ch_runtime::{Leftover, LeftoverKind};
use ch_ui::{Palette, Status};
use gpui_kit::{ClickEvent, Context, Div, FontWeight, ParentElement, Styled, div, rgb};

use super::SessionView;
use super::resume::can_resume;
use crate::view_model::{SidebarRow, age_label, explained, last_folder, row_time};
use crate::widgets::{
    Callout, Face, Run, Tone, busy_button, button, callout, card, card_fill, eyebrow, muted,
    on_ground,
};
use crate::{driver, launch};

type Discarding = Receiver<Result<Option<PathBuf>, String>>;

struct Row {
    leftover: Leftover,
    /// Discard was pressed once; the next press deletes.
    confirming: bool,
    discarding: Option<Discarding>,
    error: Option<String>,
}

/// The scan for leftovers and what the user has done with each one.
pub(super) struct Leftovers {
    scan: Option<Receiver<Result<Vec<Leftover>, String>>>,
    rows: Vec<Row>,
    scan_error: Option<String>,
    /// A folder a discard left in place because git no longer listed it.
    kept_folder: Option<PathBuf>,
}

/// What a leftover is, in a sentence.
fn describe(kind: LeftoverKind) -> &'static str {
    match kind {
        LeftoverKind::Live => "Its worktree is still there, with any changes the agent made.",
        LeftoverKind::FolderGone => "Git still lists its worktree, but the folder was deleted.",
        LeftoverKind::NoWorktree => "Only its record is left; git no longer lists the worktree.",
        LeftoverKind::RepoUnreadable => {
            "Its repository was moved or deleted, so only its record can be discarded."
        }
        LeftoverKind::NoRecord => "A C-Harness worktree with no session record.",
        LeftoverKind::Damaged => "Its session record cannot be read.",
    }
}

/// Shown on a session that stopped while waiting. Resume starts omp again, and omp does not ask
/// the old question again, so there is nothing left to approve.
const EXPIRED: &str = "It was waiting for your answer when it stopped. That request has expired and cannot be \
     answered.";

/// What the sidebar says after the repository for a session left waiting.
const WAITING_DETAIL: &str = "waiting when it stopped";

/// Whether the session's record says it was waiting for an answer when it stopped.
fn row_waiting(row: &Row) -> bool {
    row.leftover.record.as_ref().is_some_and(|r| r.needs_you)
}

fn expired(row: &Row) -> Option<&'static str> {
    row_waiting(row).then_some(EXPIRED)
}

/// What a second press of Discard deletes.
fn warning(session: &str) -> String {
    format!(
        "This deletes the worktree with any uncommitted changes, and the session's checkpoints. \
         The branch ch/{session} stays."
    )
}

impl Leftovers {
    pub(super) fn scanning(scan: Receiver<Result<Vec<Leftover>, String>>) -> Self {
        Self {
            scan: Some(scan),
            rows: Vec::new(),
            scan_error: None,
            kept_folder: None,
        }
    }

    /// Takes in what finished since the last call. True when something changed.
    pub(super) fn poll(&mut self) -> bool {
        let scanned = self.poll_scan();
        let discarded = self.poll_discards();
        scanned || discarded
    }

    fn poll_scan(&mut self) -> bool {
        let Some(rx) = &self.scan else {
            return false;
        };
        let result = match rx.try_recv() {
            Err(TryRecvError::Empty) => return false,
            Ok(result) => result,
            Err(TryRecvError::Disconnected) => {
                Err("The search stopped without saying why.".to_string())
            }
        };
        self.scan = None;
        match result {
            Ok(found) => {
                self.rows = found
                    .into_iter()
                    .map(|leftover| Row {
                        leftover,
                        confirming: false,
                        discarding: None,
                        error: None,
                    })
                    .collect();
                // Stable, so the scan's order holds within each group.
                self.rows.sort_by_key(|row| !row_waiting(row));
                self.scan_error = None;
            }
            Err(message) => self.scan_error = Some(message),
        }
        true
    }

    fn poll_discards(&mut self) -> bool {
        let mut changed = false;
        let mut kept = None;
        self.rows.retain_mut(|row| {
            let Some(rx) = &row.discarding else {
                return true;
            };
            let result = match rx.try_recv() {
                Err(TryRecvError::Empty) => return true,
                Ok(result) => result,
                Err(TryRecvError::Disconnected) => {
                    Err("The discard stopped without saying why.".to_string())
                }
            };
            changed = true;
            row.discarding = None;
            match result {
                Ok(folder) => {
                    kept = kept.take().or(folder);
                    false
                }
                Err(message) => {
                    row.error = Some(message);
                    true
                }
            }
        });
        if kept.is_some() {
            self.kept_folder = kept;
        }
        changed
    }

    /// Whether the search for leftovers is still running.
    pub(super) fn is_scanning(&self) -> bool {
        self.scan.is_some()
    }

    /// Whether any listed session was waiting for an answer when it stopped.
    pub(super) fn has_waiting(&self) -> bool {
        self.rows
            .iter()
            .any(|row| row.leftover.record.as_ref().is_some_and(|r| r.needs_you))
    }

    /// The listed sessions that were waiting for an answer when they stopped, as the sidebar
    /// lists them under Needs you. Each is named by its id, since the record keeps no prompt,
    /// and timed from when it started.
    pub(super) fn waiting_rows(&self, now_secs: u64) -> Vec<SidebarRow> {
        self.rows
            .iter()
            .filter_map(|row| {
                let record = row.leftover.record.as_ref().filter(|r| r.needs_you)?;
                let repo = last_folder(&record.repo.to_string_lossy());
                Some(SidebarRow {
                    key: row.leftover.session.clone(),
                    state: SessionState::NeedsYou,
                    title: row.leftover.session.clone(),
                    subtitle: format!("{repo} · {WAITING_DETAIL}"),
                    meta: Some(row_time(now_secs.saturating_sub(record.created_unix_secs))),
                    open: false,
                })
            })
            .collect()
    }

    fn row_mut(&mut self, session: &str) -> Option<&mut Row> {
        self.rows
            .iter_mut()
            .find(|row| row.leftover.session == session)
    }

    /// Hides `session` until the next start.
    pub(super) fn keep(&mut self, session: &str) {
        self.rows.retain(|row| row.leftover.session != session);
    }

    /// Shows why `session` could not start again.
    pub(super) fn failed(&mut self, session: &str, message: String) {
        if let Some(row) = self.row_mut(session) {
            row.confirming = false;
            row.error = Some(message);
        }
    }

    /// The first press asks for a second; the second returns true, meaning delete now. A
    /// press that is part of a double click never confirms: it would land before the warning
    /// could be read.
    fn press_discard(&mut self, session: &str, repeated: bool) -> bool {
        let Some(row) = self.row_mut(session) else {
            return false;
        };
        if row.discarding.is_some() {
            return false;
        }
        row.error = None;
        if row.confirming {
            if repeated {
                return false;
            }
            row.confirming = false;
            return true;
        }
        row.confirming = true;
        false
    }

    fn cancel(&mut self, session: &str) {
        if let Some(row) = self.row_mut(session) {
            row.confirming = false;
        }
    }

    /// The repository the scan found `session`'s worktree in.
    fn seen_in(&self, session: &str) -> Option<PathBuf> {
        let row = self
            .rows
            .iter()
            .find(|row| row.leftover.session == session)?;
        row.leftover.entry.as_ref().map(|entry| entry.repo.clone())
    }

    fn discarding(&mut self, session: &str, rx: Discarding) {
        if let Some(row) = self.row_mut(session) {
            row.discarding = Some(rx);
        }
    }
}

impl SessionView {
    fn keep_leftover(&mut self, session: &str, cx: &mut Context<Self>) {
        self.leftovers.keep(session);
        cx.notify();
    }

    fn discard_leftover(&mut self, session: &str, repeated: bool, cx: &mut Context<Self>) {
        if self.leftovers.press_discard(session, repeated) {
            let seen_in = self.leftovers.seen_in(session);
            let rx = launch::discard(&self.settings, session.to_string(), seen_in);
            self.leftovers.discarding(session, rx);
        }
        cx.notify();
    }

    fn cancel_discard(&mut self, session: &str, cx: &mut Context<Self>) {
        self.leftovers.cancel(session);
        cx.notify();
    }

    /// The leftovers card, or `None` when there is nothing to show.
    pub(super) fn leftovers_card(&self, cx: &mut Context<Self>) -> Option<Div> {
        let p = self.palette;
        let state = &self.leftovers;
        let error = state.scan_error.as_ref().map(|message| {
            callout(
                p,
                Callout::Error,
                explained("Could not look for earlier sessions", message),
            )
        });
        let kept = state.kept_folder.as_ref().map(|folder| {
            callout(
                p,
                Callout::Warning,
                format!(
                    "Git no longer listed {} as a worktree, so C-Harness left the folder in \
                     place. Delete it yourself if you do not need it.",
                    folder.display()
                ),
            )
        });
        let now = driver::epoch_ms() / 1_000;
        let list = (!state.rows.is_empty()).then(|| {
            card(p)
                .gap_3()
                .child(eyebrow(p, "Left from earlier sessions"))
                .child(muted(
                    p,
                    "An earlier run did not clean these up. Resume starts the agent again in \
                     its worktree. Keep hides one until the next start.",
                ))
                .children(state.rows.iter().map(|row| {
                    let resumable = can_resume(row.leftover.kind, &self.settings.location);
                    leftover_row(p, row, now, resumable, cx)
                }))
        });
        if error.is_none() && kept.is_none() && list.is_none() {
            return None;
        }
        Some(
            div()
                .flex()
                .flex_col()
                .gap_3()
                .children(error)
                .children(kept)
                .children(list),
        )
    }
}

/// `now` in seconds since the Unix epoch, like the record's start time.
fn leftover_row(
    p: Palette,
    row: &Row,
    now: u64,
    resumable: bool,
    cx: &mut Context<SessionView>,
) -> Div {
    let session = &row.leftover.session;
    let started = row.leftover.record.as_ref().map(|record| {
        muted(
            p,
            format!("Started {}", age_label(now, record.created_unix_secs)),
        )
    });
    let path = row
        .leftover
        .worktree()
        .map(|path| muted(p, path.display().to_string()));
    let expired = expired(row).map(|text| {
        div()
            .text_xs()
            .text_color(rgb(p.status(Status::NeedsYou)))
            .child(text)
    });
    // The warning before a delete reads at full contrast, not muted like the details above it.
    let note = row
        .confirming
        .then(|| {
            div()
                .text_xs()
                .text_color(rgb(p.text))
                .child(warning(session))
        })
        .or_else(|| {
            row.error.as_ref().map(|e| {
                div()
                    .text_xs()
                    .text_color(rgb(p.status(Status::Error)))
                    .child(e.clone())
            })
        });
    div()
        .flex()
        .flex_col()
        .gap_1()
        .pt_2()
        .border_t_1()
        .border_color(rgb(p.border))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .min_w_0()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(session.clone()),
                        )
                        .child(muted(p, describe(row.leftover.kind)))
                        .children(started)
                        .children(expired)
                        .children(path),
                )
                .child(row_actions(p, row, resumable, cx)),
        )
        .children(note)
}

/// Resume when it can, then Keep (or Cancel while confirming) and Discard.
fn row_actions(p: Palette, row: &Row, resumable: bool, cx: &mut Context<SessionView>) -> Div {
    let session = row.leftover.session.clone();
    let busy = row.discarding.is_some();
    let resume = (resumable && !busy && !row.confirming).then(|| {
        let id = session.clone();
        button(
            p,
            format!("leftover-resume-{session}"),
            "Resume",
            Tone::Primary,
            true,
        )
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            this.resume_leftover(&id, cx);
        }))
    });
    let first = if row.confirming {
        let id = session.clone();
        button(
            p,
            format!("leftover-cancel-{session}"),
            "Cancel",
            Tone::Plain,
            true,
        )
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            this.cancel_discard(&id, cx);
        }))
    } else {
        let id = session.clone();
        button(
            p,
            format!("leftover-keep-{session}"),
            "Keep",
            Tone::Plain,
            !busy,
        )
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.keep_leftover(&id, cx)))
    };
    let discard = format!("leftover-discard-{session}");
    let id = session.clone();
    let on_discard = cx.listener(move |this, event: &ClickEvent, _, cx| {
        this.discard_leftover(&id, event.click_count() > 1, cx);
    });
    // Deleting starts only from the warning, so the ring and the verb take the place of
    // "Discard for good", in its tone and its width.
    let second = if busy || row.confirming {
        busy_button(
            p,
            discard,
            &Face::text("Discard for good"),
            "Discarding",
            Tone::Danger,
            Run::of(true, busy),
        )
    } else {
        button(p, discard, "Discard", Tone::Plain, true)
    }
    .on_click(on_discard);
    // The row sits in the leftovers card, so each focus ring leaves its gap in the card's fill.
    let ground = card_fill(p);
    div()
        .flex()
        .flex_none()
        .gap_2()
        .children(resume.map(|resume| on_ground(resume, p, ground)))
        .child(on_ground(first, p, ground))
        .child(on_ground(second, p, ground))
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use ch_runtime::SessionRecord;

    use super::*;

    fn leftover(session: &str, kind: LeftoverKind) -> Leftover {
        Leftover {
            session: session.to_string(),
            kind,
            record: None,
            entry: None,
        }
    }

    fn waiting_leftover(session: &str) -> Leftover {
        Leftover {
            record: Some(SessionRecord {
                session: session.to_string(),
                repo: PathBuf::from("/repo"),
                worktree: PathBuf::from("/worktrees").join(session),
                branch: format!("ch/{session}"),
                base_commit: "abc".to_string(),
                created_unix_secs: 0,
                omp_session_file: None,
                needs_you: true,
            }),
            ..leftover(session, LeftoverKind::Live)
        }
    }

    fn scanned(leftovers: Vec<Leftover>) -> Leftovers {
        let (tx, rx) = mpsc::channel();
        let mut state = Leftovers::scanning(rx);
        tx.send(Ok(leftovers)).unwrap();
        assert!(state.poll());
        state
    }

    fn found(sessions: &[&str]) -> Leftovers {
        scanned(
            sessions
                .iter()
                .map(|s| leftover(s, LeftoverKind::Live))
                .collect(),
        )
    }

    fn sessions(state: &Leftovers) -> Vec<&str> {
        state
            .rows
            .iter()
            .map(|row| row.leftover.session.as_str())
            .collect()
    }

    #[test]
    fn each_kind_reads_differently() {
        let kinds = [
            LeftoverKind::Live,
            LeftoverKind::FolderGone,
            LeftoverKind::NoWorktree,
            LeftoverKind::RepoUnreadable,
            LeftoverKind::NoRecord,
            LeftoverKind::Damaged,
        ];
        let mut texts: Vec<_> = kinds.into_iter().map(describe).collect();
        texts.sort_unstable();
        texts.dedup();
        assert_eq!(texts.len(), kinds.len());
        assert!(warning("s1").contains("ch/s1"));
    }

    #[test]
    fn nothing_shows_until_the_scan_answers() {
        let (tx, rx) = mpsc::channel();
        let mut state = Leftovers::scanning(rx);
        assert!(!state.poll());
        tx.send(Err("git is missing".to_string())).unwrap();
        assert!(state.poll());
        assert_eq!(state.scan_error.as_deref(), Some("git is missing"));
        assert!(!state.poll());
    }

    #[test]
    fn keep_hides_only_that_session() {
        let mut state = found(&["s1", "s2"]);
        state.keep("s1");
        assert_eq!(sessions(&state), ["s2"]);
    }

    #[test]
    fn sessions_left_waiting_come_first_and_are_counted() {
        let mut state = scanned(vec![
            leftover("s1", LeftoverKind::Live),
            waiting_leftover("s2"),
            leftover("s3", LeftoverKind::NoRecord),
            waiting_leftover("s4"),
        ]);
        assert_eq!(sessions(&state), ["s2", "s4", "s1", "s3"]);
        assert_eq!(waiting_keys(&state), ["s2", "s4"]);
        state.keep("s2");
        assert_eq!(waiting_keys(&state), ["s4"]);
    }

    fn waiting_keys(state: &Leftovers) -> Vec<String> {
        state
            .waiting_rows(0)
            .into_iter()
            .map(|row| row.key)
            .collect()
    }

    #[test]
    fn a_session_left_waiting_lists_under_needs_you_with_its_age() {
        let state = scanned(vec![waiting_leftover("s1")]);
        let rows = state.waiting_rows(11 * 60 + 20);
        assert_eq!(
            rows,
            [SidebarRow {
                key: "s1".to_string(),
                state: SessionState::NeedsYou,
                title: "s1".to_string(),
                subtitle: "repo · waiting when it stopped".to_string(),
                meta: Some("11:20".to_string()),
                open: false,
            }]
        );
    }

    #[test]
    fn the_sidebar_knows_while_the_search_runs() {
        let (tx, rx) = mpsc::channel();
        let mut state = Leftovers::scanning(rx);
        assert!(state.is_scanning());
        tx.send(Ok(Vec::new())).unwrap();
        assert!(state.poll());
        assert!(!state.is_scanning());
        assert_eq!(state.waiting_rows(0), Vec::new());
    }

    #[test]
    fn only_a_session_left_waiting_says_its_request_expired() {
        let state = scanned(vec![
            waiting_leftover("s1"),
            leftover("s2", LeftoverKind::Live),
        ]);
        assert_eq!(expired(&state.rows[0]), Some(EXPIRED));
        assert_eq!(expired(&state.rows[1]), None);
        assert!(EXPIRED.contains("cannot be answered"));
    }

    #[test]
    fn a_failed_resume_shows_its_reason_on_the_row() {
        let mut state = found(&["s1", "s2"]);
        assert!(!state.press_discard("s1", false));
        state.failed("s1", "omp is missing".to_string());
        state.failed("missing", "ignored".to_string());
        assert_eq!(sessions(&state), ["s1", "s2"]);
        assert_eq!(state.rows[0].error.as_deref(), Some("omp is missing"));
        assert!(!state.rows[0].confirming);
        assert!(state.rows[1].error.is_none());
    }

    #[test]
    fn discard_needs_a_second_press_and_cancel_resets_it() {
        let mut state = found(&["s1"]);
        assert!(!state.press_discard("s1", false));
        state.cancel("s1");
        assert!(!state.press_discard("s1", false));
        assert!(state.press_discard("s1", false));
        assert!(!state.press_discard("missing", false));
    }

    #[test]
    fn a_double_click_on_discard_does_not_delete() {
        let mut state = found(&["s1"]);
        assert!(!state.press_discard("s1", false));
        assert!(
            !state.press_discard("s1", true),
            "the double click's second half"
        );
        assert!(!state.press_discard("s1", true), "a triple click");
        assert!(state.rows[0].confirming, "the warning stays up");
        assert!(state.press_discard("s1", false));
    }

    #[test]
    fn a_finished_discard_drops_the_row_and_names_a_kept_folder() {
        let mut state = found(&["s1", "s2", "s3"]);
        let mut senders = Vec::new();
        for session in ["s1", "s2", "s3"] {
            let (tx, rx) = mpsc::channel();
            state.discarding(session, rx);
            senders.push(tx);
        }
        assert!(
            !state.press_discard("s1", false),
            "a busy row ignores presses"
        );

        senders[0].send(Ok(None)).unwrap();
        senders[1]
            .send(Ok(Some(PathBuf::from("/kept/s2"))))
            .unwrap();
        senders[2].send(Err("locked".to_string())).unwrap();
        assert!(state.poll());

        assert_eq!(sessions(&state), ["s3"]);
        assert_eq!(state.rows[0].error.as_deref(), Some("locked"));
        assert!(state.rows[0].discarding.is_none());
        assert_eq!(state.kept_folder, Some(PathBuf::from("/kept/s2")));
    }
}
