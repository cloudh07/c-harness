//! The sentence a tool row reads as. The board names what a call does in plain words, never the
//! tool's identifier: "Running a shell command" while it runs, "Ran a shell command" once it is
//! through, and "Edit a file" beside a failure, since the edit never happened.
//!
//! The core keeps only a call's name and status today, so the sentence names the kind of work and
//! not the file or the command. Those wait for the core.

use ch_ui::ToolGroup;

/// Tools that look for files rather than read one. [`ToolGroup`] counts them as reading, which
/// is right for their icon, but "Read a file" would be wrong for a search.
const SEARCH_TOOLS: &[&str] = &["grep", "find", "ls", "glob", "search"];

/// What a tool call does, as far as its sentence goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Read,
    Search,
    Edit,
    Shell,
    Web,
    Mcp,
    Agent,
    Other,
}

impl Action {
    /// The action for a tool called `tool`, with case and spaces around it ignored.
    pub fn of(tool: &str) -> Self {
        let name = tool.trim().to_ascii_lowercase();
        if SEARCH_TOOLS.contains(&name.as_str()) {
            return Action::Search;
        }
        match ToolGroup::of(&name) {
            ToolGroup::Read => Action::Read,
            ToolGroup::Edit => Action::Edit,
            ToolGroup::Shell => Action::Shell,
            ToolGroup::Web => Action::Web,
            ToolGroup::Mcp => Action::Mcp,
            ToolGroup::Agent => Action::Agent,
            ToolGroup::Other => Action::Other,
        }
    }

    /// The group whose icon the row shows. A search shows the reading icon.
    pub fn group(self) -> ToolGroup {
        match self {
            Action::Read | Action::Search => ToolGroup::Read,
            Action::Edit => ToolGroup::Edit,
            Action::Shell => ToolGroup::Shell,
            Action::Web => ToolGroup::Web,
            Action::Mcp => ToolGroup::Mcp,
            Action::Agent => ToolGroup::Agent,
            Action::Other => ToolGroup::Other,
        }
    }

    /// While the call runs.
    pub fn doing(self) -> &'static str {
        match self {
            Action::Read => "Reading a file",
            Action::Search => "Searching the files",
            Action::Edit => "Editing a file",
            Action::Shell => "Running a shell command",
            Action::Web => "Using the web",
            Action::Mcp => "Using a connected tool",
            Action::Agent => "Running a subagent",
            Action::Other => "Using a tool",
        }
    }

    /// Once the call has gone through.
    pub fn done(self) -> &'static str {
        match self {
            Action::Read => "Read a file",
            Action::Search => "Searched the files",
            Action::Edit => "Edited a file",
            Action::Shell => "Ran a shell command",
            Action::Web => "Used the web",
            Action::Mcp => "Used a connected tool",
            Action::Agent => "Ran a subagent",
            Action::Other => "Used a tool",
        }
    }

    /// Beside a failure: what was tried, since it did not happen.
    pub fn tried(self) -> &'static str {
        match self {
            Action::Read => "Read a file",
            Action::Search => "Search the files",
            Action::Edit => "Edit a file",
            Action::Shell => "Run a shell command",
            Action::Web => "Use the web",
            Action::Mcp => "Use a connected tool",
            Action::Agent => "Run a subagent",
            Action::Other => "Use a tool",
        }
    }

    /// While the call waits for the person to approve it.
    pub fn wants(self) -> &'static str {
        match self {
            Action::Read => "Wants to read a file",
            Action::Search => "Wants to search the files",
            Action::Edit => "Wants to edit a file",
            Action::Shell => "Wants to run a shell command",
            Action::Web => "Wants to use the web",
            Action::Mcp => "Wants to use a connected tool",
            Action::Agent => "Wants to run a subagent",
            Action::Other => "Wants to use a tool",
        }
    }

    /// A trace whose turn ended on this call failing.
    pub fn stopped_at(self) -> &'static str {
        match self {
            Action::Read => "Stopped at a failed read",
            Action::Search => "Stopped at a failed search",
            Action::Edit => "Stopped at a failed edit",
            Action::Shell => "Stopped at a failed command",
            Action::Web => "Stopped at a failed web request",
            Action::Mcp => "Stopped at a failed connected tool",
            Action::Agent => "Stopped at a failed subagent",
            Action::Other => "Stopped at a failed tool",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Action; 8] = [
        Action::Read,
        Action::Search,
        Action::Edit,
        Action::Shell,
        Action::Web,
        Action::Mcp,
        Action::Agent,
        Action::Other,
    ];

    #[test]
    fn the_boards_three_sentences_come_out_word_for_word() {
        assert_eq!(Action::of("bash").doing(), "Running a shell command");
        assert_eq!(Action::of("bash").done(), "Ran a shell command");
        assert_eq!(Action::of("edit").tried(), "Edit a file");
        assert_eq!(Action::of("bash").wants(), "Wants to run a shell command");
        assert_eq!(
            Action::of("bash").stopped_at(),
            "Stopped at a failed command"
        );
    }

    #[test]
    fn a_call_waiting_on_the_person_wants_what_it_would_try() {
        for action in ALL {
            let tried = action.tried();
            let lower: String = tried
                .chars()
                .take(1)
                .flat_map(char::to_lowercase)
                .chain(tried.chars().skip(1))
                .collect();
            assert_eq!(action.wants(), format!("Wants to {lower}"), "{action:?}");
        }
    }

    #[test]
    fn a_search_is_not_called_reading_a_file() {
        for tool in ["grep", "find", "ls", "glob", "search", " Grep "] {
            assert_eq!(Action::of(tool), Action::Search, "{tool}");
        }
        assert_eq!(Action::of("read"), Action::Read);
        assert_eq!(Action::of("grep").done(), "Searched the files");
    }

    #[test]
    fn a_search_keeps_the_reading_icon() {
        assert_eq!(Action::Search.group(), ToolGroup::Read);
        assert_eq!(Action::of("grep").group(), ToolGroup::of("grep"));
    }

    #[test]
    fn every_other_tool_follows_its_group() {
        let cases = [
            ("write", Action::Edit),
            ("apply_patch", Action::Edit),
            ("shell", Action::Shell),
            ("web_fetch", Action::Web),
            ("mcp__github__search", Action::Mcp),
            ("task", Action::Agent),
            ("todo_write", Action::Other),
            ("", Action::Other),
        ];
        for (tool, action) in cases {
            assert_eq!(Action::of(tool), action, "{tool:?}");
            assert_eq!(action.group(), ToolGroup::of(tool), "{tool:?}");
        }
    }

    #[test]
    fn each_action_has_its_own_words_in_each_tense() {
        for words in [
            Action::doing,
            Action::done,
            Action::tried,
            Action::wants,
            Action::stopped_at,
        ] {
            let mut all: Vec<&str> = ALL.into_iter().map(words).collect();
            all.sort_unstable();
            all.dedup();
            assert_eq!(all.len(), ALL.len());
        }
    }

    #[test]
    fn every_sentence_starts_with_a_capital_and_has_no_full_stop() {
        for action in ALL {
            for words in [
                action.doing(),
                action.done(),
                action.tried(),
                action.wants(),
                action.stopped_at(),
            ] {
                assert!(words.starts_with(char::is_uppercase), "{words}");
                assert!(!words.ends_with('.'), "{words}");
            }
        }
    }
}
