//! The words a settled trace's header reads as: what the turn's calls did, counted. The board's
//! "Read 4 files, searched twice" names each kind of work once, in the order the turn first did
//! it. Past two kinds the sentence runs long, so the header counts the calls instead, as the
//! board's "3 tool calls" does.
//!
//! The core reports a call's tool and not its file, so "read 4 files" counts four reads; two of
//! them may have read the same file.

use super::tool_words::Action;

/// Past this many kinds of work, the header counts calls instead of naming them.
const MOST_KINDS: usize = 2;

/// The header's words for a turn whose calls did `actions`, in the order they ran.
pub fn trace_summary(actions: &[Action]) -> String {
    let kinds: Vec<Action> = actions
        .iter()
        .enumerate()
        .filter(|&(at, action)| !actions[..at].contains(action))
        .map(|(_, action)| *action)
        .collect();
    if kinds.is_empty() || kinds.len() > MOST_KINDS {
        return calls(actions.len());
    }
    let phrases: Vec<String> = kinds
        .iter()
        .map(|&kind| {
            let count = actions.iter().filter(|&&action| action == kind).count();
            phrase(kind, count)
        })
        .collect();
    capitalised(&phrases.join(", "))
}

/// The count of calls, for a turn that did too many kinds of work to name.
fn calls(count: usize) -> String {
    if count == 1 {
        "1 tool call".to_owned()
    } else {
        format!("{count} tool calls")
    }
}

/// One kind of work done `count` times, in the words a tool row's settled sentence uses.
fn phrase(kind: Action, count: usize) -> String {
    let once = count == 1;
    match kind {
        Action::Read if once => "read a file".to_owned(),
        Action::Read => format!("read {count} files"),
        Action::Search => match count {
            1 => "searched once".to_owned(),
            2 => "searched twice".to_owned(),
            _ => format!("searched {count} times"),
        },
        Action::Edit if once => "edited a file".to_owned(),
        Action::Edit => format!("edited {count} files"),
        Action::Shell if once => "ran a shell command".to_owned(),
        Action::Shell => format!("ran {count} shell commands"),
        Action::Web if once => "used the web".to_owned(),
        Action::Web => format!("used the web {count} times"),
        Action::Mcp if once => "used a connected tool".to_owned(),
        Action::Mcp => format!("used {count} connected tools"),
        Action::Agent if once => "ran a subagent".to_owned(),
        Action::Agent => format!("ran {count} subagents"),
        Action::Other if once => "used a tool".to_owned(),
        Action::Other => format!("used {count} tools"),
    }
}

/// `text` with its first letter made a capital.
fn capitalised(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const READ: Action = Action::Read;
    const SEARCH: Action = Action::Search;

    #[test]
    fn the_boards_settled_headers_come_out_word_for_word() {
        assert_eq!(
            trace_summary(&[READ, READ, READ, READ, SEARCH, SEARCH]),
            "Read 4 files, searched twice"
        );
        assert_eq!(
            trace_summary(&[READ, READ, SEARCH]),
            "Read 2 files, searched once"
        );
        assert_eq!(
            trace_summary(&[READ, Action::Edit, Action::Shell]),
            "3 tool calls"
        );
    }

    #[test]
    fn kinds_come_in_the_order_the_turn_first_did_them_and_count_across_it() {
        assert_eq!(
            trace_summary(&[SEARCH, READ, SEARCH, READ, READ, READ]),
            "Searched twice, read 4 files"
        );
    }

    #[test]
    fn one_kind_reads_as_the_rows_sentence_and_counts_after_that() {
        assert_eq!(trace_summary(&[Action::Shell]), "Ran a shell command");
        assert_eq!(trace_summary(&[Action::Shell; 3]), "Ran 3 shell commands");
        assert_eq!(trace_summary(&[SEARCH; 5]), "Searched 5 times");
        assert_eq!(trace_summary(&[Action::Edit; 2]), "Edited 2 files");
        assert_eq!(
            trace_summary(&[Action::Web, Action::Web]),
            "Used the web 2 times"
        );
    }

    #[test]
    fn past_two_kinds_the_header_counts_the_calls() {
        assert_eq!(
            trace_summary(&[READ, READ, SEARCH, Action::Edit, Action::Agent]),
            "5 tool calls"
        );
    }

    #[test]
    fn a_turn_without_calls_says_so_in_a_count() {
        assert_eq!(trace_summary(&[]), "0 tool calls");
    }
}
