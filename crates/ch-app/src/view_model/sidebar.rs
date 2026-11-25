//! The sidebar's session list: which group a session sits in, the words under its title, and
//! the time at the end of its row.
//!
//! The board groups sessions by what they ask of the person: first what waits on them, then
//! what is at work, then what is ready to look at, and last what is resting or done.

use ch_core::{FailureKind, SessionState};

const MINUTE: u64 = 60;
const HOUR: u64 = 3_600;
const DAY: u64 = 86_400;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    NeedsYou,
    Running,
    Review,
    Earlier,
}

impl Group {
    /// In the order the sidebar lists them.
    pub const ALL: [Group; 4] = [
        Group::NeedsYou,
        Group::Running,
        Group::Review,
        Group::Earlier,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Group::NeedsYou => "Needs you",
            Group::Running => "Running",
            Group::Review => "Ready for review",
            Group::Earlier => "Earlier",
        }
    }
}

/// A failed run waits on the person, so it sits with what needs them. An idle session has
/// nothing running and asks nothing yet, so it rests under Earlier with what has landed.
pub fn group_of(state: SessionState) -> Group {
    match state {
        SessionState::NeedsYou | SessionState::Failed => Group::NeedsYou,
        SessionState::Starting | SessionState::Running => Group::Running,
        SessionState::NeedsReview => Group::Review,
        SessionState::Idle | SessionState::Landed => Group::Earlier,
    }
}

/// The state a row is drawn as and the words after the repository in its second line.
///
/// A runner that went away mid-session and a failure only a person can clear both wait on the
/// person, so both read as Needs you.
pub fn row_status(
    state: SessionState,
    failure: Option<FailureKind>,
    disconnected: bool,
    files_changed: Option<u32>,
) -> (SessionState, String) {
    if disconnected {
        return (SessionState::NeedsYou, "disconnected".to_string());
    }
    if state == SessionState::Failed && failure == Some(FailureKind::NeedsHuman) {
        return (SessionState::NeedsYou, "needs you to act".to_string());
    }
    let detail = match state {
        SessionState::Idle => "waiting for a prompt".to_string(),
        SessionState::Starting => "starting".to_string(),
        SessionState::Running => "running".to_string(),
        SessionState::NeedsYou => "waiting for approval".to_string(),
        SessionState::NeedsReview => match files_changed {
            Some(1) => "1 file changed".to_string(),
            Some(files) => format!("{files} files changed"),
            None => "ready for review".to_string(),
        },
        SessionState::Landed => "landed".to_string(),
        SessionState::Failed => "failed".to_string(),
    };
    (state, detail)
}

/// When a session started, in seconds since the Unix epoch, read from its id (`s` and the
/// milliseconds it started at). `None` for an id from another scheme.
pub fn session_started_secs(session: &str) -> Option<u64> {
    let ms: u64 = session.strip_prefix('s')?.parse().ok()?;
    Some(ms / 1_000)
}

/// How long a session has been going, short enough for the end of a row: minutes and seconds
/// within the hour, then whole hours, then whole days.
pub fn row_time(secs: u64) -> String {
    match secs {
        0..HOUR => format!("{}:{:02}", secs / MINUTE, secs % MINUTE),
        HOUR..DAY => format!("{}h", secs / HOUR),
        _ => format!("{}d", secs / DAY),
    }
}

/// One session as the sidebar lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SidebarRow {
    /// Unique in the list: the session id, or a fixed word for a session that has none.
    pub key: String,
    pub state: SessionState,
    pub title: String,
    pub subtitle: String,
    pub meta: Option<String>,
    /// The session open in the window, which the list marks as selected.
    pub open: bool,
}

/// The rows under their groups, in the sidebar's order. A group with no session is left out,
/// and rows keep the order they came in within their group.
pub fn grouped(rows: Vec<SidebarRow>) -> Vec<(Group, Vec<SidebarRow>)> {
    let mut groups: Vec<(Group, Vec<SidebarRow>)> =
        Group::ALL.iter().map(|&g| (g, Vec::new())).collect();
    for row in rows {
        let group = group_of(row.state);
        if let Some((_, list)) = groups.iter_mut().find(|(g, _)| *g == group) {
            list.push(row);
        }
    }
    groups.retain(|(_, list)| !list.is_empty());
    groups
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view_model::SESSION_STATES;

    fn row(key: &str, state: SessionState) -> SidebarRow {
        SidebarRow {
            key: key.to_string(),
            state,
            title: key.to_string(),
            subtitle: String::new(),
            meta: None,
            open: false,
        }
    }

    #[test]
    fn every_state_sits_in_one_group() {
        let groups: Vec<Group> = SESSION_STATES.into_iter().map(group_of).collect();
        assert_eq!(
            groups,
            [
                Group::Earlier,  // Idle
                Group::Running,  // Starting
                Group::Running,  // Running
                Group::NeedsYou, // NeedsYou
                Group::Review,   // NeedsReview
                Group::Earlier,  // Landed
                Group::NeedsYou, // Failed
            ]
        );
    }

    #[test]
    fn groups_read_as_the_board_names_them() {
        let labels: Vec<&str> = Group::ALL.into_iter().map(Group::label).collect();
        assert_eq!(
            labels,
            ["Needs you", "Running", "Ready for review", "Earlier"]
        );
    }

    #[test]
    fn a_dropped_runner_and_a_human_only_failure_wait_on_the_person() {
        assert_eq!(
            row_status(SessionState::Running, None, true, None),
            (SessionState::NeedsYou, "disconnected".to_string())
        );
        assert_eq!(
            row_status(
                SessionState::Failed,
                Some(FailureKind::NeedsHuman),
                false,
                None
            ),
            (SessionState::NeedsYou, "needs you to act".to_string())
        );
        assert_eq!(
            row_status(
                SessionState::Failed,
                Some(FailureKind::Permanent),
                false,
                None
            ),
            (SessionState::Failed, "failed".to_string())
        );
    }

    #[test]
    fn a_review_row_counts_the_files_when_the_diff_is_known() {
        let detail = |files| row_status(SessionState::NeedsReview, None, false, files).1;
        assert_eq!(detail(Some(1)), "1 file changed");
        assert_eq!(detail(Some(4)), "4 files changed");
        assert_eq!(detail(None), "ready for review");
    }

    #[test]
    fn other_states_keep_their_state_and_say_it_in_words() {
        let detail = |state| row_status(state, None, false, None);
        assert_eq!(
            detail(SessionState::NeedsYou),
            (SessionState::NeedsYou, "waiting for approval".to_string())
        );
        assert_eq!(detail(SessionState::Running).1, "running");
        assert_eq!(detail(SessionState::Starting).1, "starting");
        assert_eq!(detail(SessionState::Idle).1, "waiting for a prompt");
        assert_eq!(detail(SessionState::Landed).1, "landed");
    }

    #[test]
    fn a_session_id_holds_its_start() {
        assert_eq!(session_started_secs("s1700000000123"), Some(1_700_000_000));
        assert_eq!(session_started_secs("1700000000123"), None);
        assert_eq!(session_started_secs("sabc"), None);
        assert_eq!(session_started_secs("s"), None);
    }

    #[test]
    fn row_time_counts_minutes_then_hours_then_days() {
        assert_eq!(row_time(0), "0:00");
        assert_eq!(row_time(8), "0:08");
        assert_eq!(row_time(42), "0:42");
        assert_eq!(row_time(11 * MINUTE + 20), "11:20");
        assert_eq!(row_time(HOUR - 1), "59:59");
        assert_eq!(row_time(HOUR), "1h");
        assert_eq!(row_time(DAY - 1), "23h");
        assert_eq!(row_time(DAY), "1d");
        assert_eq!(row_time(9 * DAY + 5), "9d");
    }

    #[test]
    fn grouping_keeps_the_board_order_and_drops_empty_groups() {
        let rows = vec![
            row("landed", SessionState::Landed),
            row("open", SessionState::NeedsYou),
            row("idle", SessionState::Idle),
            row("left", SessionState::NeedsYou),
        ];
        let groups = grouped(rows);
        let shape: Vec<(Group, Vec<&str>)> = groups
            .iter()
            .map(|(g, list)| (*g, list.iter().map(|r| r.key.as_str()).collect()))
            .collect();
        assert_eq!(
            shape,
            [
                (Group::NeedsYou, vec!["open", "left"]),
                (Group::Earlier, vec!["landed", "idle"]),
            ]
        );
        assert_eq!(grouped(Vec::new()), Vec::new());
    }
}
