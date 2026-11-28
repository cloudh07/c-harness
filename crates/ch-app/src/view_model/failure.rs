//! What the session screen says about a failure.

use ch_core::{Failure, FailureKind};
use ch_protocol::runner::SecretScan;

const TRANSIENT_HINT: &str = "The provider may accept it later. Send the prompt again to retry.";
const NEEDS_HUMAN_HINT: &str =
    "Check the provider key, the account or omp's cost cap, then send the prompt again.";
const SECRETS_HINT: &str = "Remove them and land again. If each one is safe to publish, choose \
     Land anyway in the inspector.";
const TOO_LARGE_HINT: &str = "Make the change smaller, or choose Land anyway in the inspector \
     to land it without a scan.";
/// Shown under a run that ended with nothing in it, in a session that keeps checkpoints.
pub const EMPTY_RUN_NOTE: &str =
    "The model sent no reply and called no tools, so no checkpoint was saved.";

/// One line of the secret findings list: where it is and what it looks like, never the value.
#[derive(Debug, PartialEq, Eq)]
pub struct SecretRow {
    pub place: String,
    pub kind: &'static str,
}

/// The first `shown` findings, and how many more the list leaves out, counting the ones the
/// runner found but did not send.
pub fn secret_rows(scan: &SecretScan, shown: usize) -> (Vec<SecretRow>, usize) {
    let rows = scan
        .findings
        .iter()
        .take(shown)
        .map(|finding| SecretRow {
            place: format!("{}:{}", finding.path, finding.line),
            kind: finding.kind.label(),
        })
        .collect();
    let unsent = usize::try_from(scan.more).unwrap_or(usize::MAX);
    let hidden = scan
        .findings
        .len()
        .saturating_sub(shown)
        .saturating_add(unsent);
    (rows, hidden)
}

/// The words a callout uses for a runner stage. Most stage names already read as words.
fn stage_label(stage: &str) -> &str {
    match stage {
        "repo" => "the repository check",
        other => other,
    }
}

/// `text` ending in a full stop, unless it already ends a sentence.
pub fn stopped(text: &str) -> String {
    if text.ends_with(['.', '!', '?']) {
        text.to_owned()
    } else {
        format!("{text}.")
    }
}

/// `text` as a sentence of its own: capitalised and stopped. Empty stays empty.
fn sentence(text: &str) -> String {
    let text = text.trim();
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => stopped(&first.to_uppercase().chain(chars).collect::<String>()),
        None => String::new(),
    }
}

/// What happened, then the error that says how: "Failed during land: the push was refused."
pub fn explained(lead: &str, message: &str) -> String {
    let message = message.trim();
    if message.is_empty() {
        format!("{lead}.")
    } else {
        format!("{lead}: {}", stopped(message))
    }
}

/// Sentences run together, skipping any that are empty.
fn say(parts: &[&str]) -> String {
    parts
        .iter()
        .map(|part| part.trim())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The callout for a failure, as plain sentences: what happened, then what to do.
pub fn failure_text(failure: &Failure) -> String {
    let stage = stage_label(&failure.stage);
    let message = failure.message.as_str();
    match failure.kind {
        FailureKind::Transient => say(&[&explained("Gave up", message), TRANSIENT_HINT]),
        FailureKind::NeedsHuman => match &failure.secret_scan {
            Some(scan) if scan.too_large => say(&[
                "Too large to scan for secrets.",
                &sentence(message),
                TOO_LARGE_HINT,
            ]),
            Some(_) => say(&[
                "Possible secrets in this change.",
                &sentence(message),
                SECRETS_HINT,
            ]),
            None => say(&[
                &explained(&format!("Action needed during {stage}"), message),
                NEEDS_HUMAN_HINT,
            ]),
        },
        FailureKind::Permanent => explained(&format!("Failed during {stage}"), message),
    }
}

/// The callout for something the runner could not do that did not end the run.
pub fn warning_text(warning: &Failure) -> String {
    explained(
        &format!("Could not {}", stage_label(&warning.stage)),
        &warning.message,
    )
}

#[cfg(test)]
mod tests {
    use ch_protocol::runner::{SecretFinding, SecretKind};

    use super::*;

    fn failure(kind: FailureKind) -> Failure {
        Failure {
            stage: "prompt".into(),
            kind,
            message: "529 overloaded".into(),
            secret_scan: None,
        }
    }

    fn finding(path: &str, line: u32, kind: SecretKind) -> SecretFinding {
        SecretFinding {
            path: path.into(),
            line,
            kind,
        }
    }

    fn scan(findings: Vec<SecretFinding>, more: u32, too_large: bool) -> SecretScan {
        SecretScan {
            tree: "4b825dc".into(),
            findings,
            more,
            too_large,
        }
    }

    fn refused_land(scan: SecretScan) -> Failure {
        Failure {
            stage: "land".into(),
            kind: FailureKind::NeedsHuman,
            message: "nothing was landed: lines this change adds look like secrets: a.ts:3 \
                      (provider token)"
                .into(),
            secret_scan: Some(scan),
        }
    }

    #[test]
    fn a_land_the_secret_scan_refused_points_at_the_lines_not_the_provider_key() {
        let found = scan(
            vec![finding("a.ts", 3, SecretKind::ProviderToken)],
            0,
            false,
        );
        let text = failure_text(&refused_land(found));
        assert!(
            text.starts_with("Possible secrets in this change. Nothing was landed: "),
            "{text}"
        );
        assert!(text.contains("a.ts:3"), "{text}");
        assert!(text.ends_with(SECRETS_HINT), "{text}");
        assert!(!text.contains(NEEDS_HUMAN_HINT), "{text}");
    }

    #[test]
    fn a_change_too_large_to_scan_says_so_and_how_to_land_it() {
        let text = failure_text(&refused_land(scan(Vec::new(), 0, true)));
        assert!(
            text.starts_with("Too large to scan for secrets. "),
            "{text}"
        );
        assert!(text.ends_with(TOO_LARGE_HINT), "{text}");
    }

    #[test]
    fn the_land_anyway_hints_send_you_to_the_inspector_where_the_button_is() {
        for hint in [SECRETS_HINT, TOO_LARGE_HINT] {
            assert!(hint.contains("Land anyway in the inspector"), "{hint}");
            assert!(!hint.contains("review panel"), "{hint}");
        }
    }

    #[test]
    fn the_findings_list_shows_place_and_kind_and_counts_the_rest() {
        let found = scan(
            vec![
                finding("src/deep/config.ts", 3, SecretKind::ProviderToken),
                finding("id_rsa", 1, SecretKind::PrivateKey),
                finding("b.env", 9, SecretKind::ProviderToken),
            ],
            4,
            false,
        );
        let (rows, hidden) = secret_rows(&found, 2);
        assert_eq!(
            rows,
            vec![
                SecretRow {
                    place: "src/deep/config.ts:3".into(),
                    kind: "provider token",
                },
                SecretRow {
                    place: "id_rsa:1".into(),
                    kind: "private key",
                },
            ]
        );
        assert_eq!(hidden, 5, "one past the cut, four the runner did not send");
        assert_eq!(secret_rows(&found, 10).1, 4);
    }

    #[test]
    fn a_transient_failure_says_it_gave_up_and_that_later_may_work() {
        assert_eq!(
            failure_text(&failure(FailureKind::Transient)),
            format!("Gave up: 529 overloaded. {TRANSIENT_HINT}")
        );
    }

    #[test]
    fn a_failure_that_needs_a_person_says_what_to_check() {
        assert_eq!(
            failure_text(&failure(FailureKind::NeedsHuman)),
            format!("Action needed during prompt: 529 overloaded. {NEEDS_HUMAN_HINT}")
        );
    }

    #[test]
    fn a_permanent_failure_offers_no_retry() {
        assert_eq!(
            failure_text(&failure(FailureKind::Permanent)),
            "Failed during prompt: 529 overloaded."
        );
    }

    #[test]
    fn a_failed_repository_check_is_named_in_words_and_stopped_once() {
        let repo = Failure {
            stage: "repo".into(),
            kind: FailureKind::Permanent,
            message: "git rev-parse HEAD did not finish within 30 seconds.".into(),
            secret_scan: None,
        };
        assert_eq!(
            failure_text(&repo),
            "Failed during the repository check: git rev-parse HEAD did not finish within 30 \
             seconds."
        );
    }

    #[test]
    fn a_failure_with_no_message_still_reads_as_sentences() {
        let silent = Failure {
            message: "  ".into(),
            ..failure(FailureKind::Permanent)
        };
        assert_eq!(failure_text(&silent), "Failed during prompt.");
        let refused = Failure {
            message: String::new(),
            ..refused_land(scan(Vec::new(), 0, false))
        };
        assert_eq!(
            failure_text(&refused),
            format!("Possible secrets in this change. {SECRETS_HINT}")
        );
    }

    #[test]
    fn a_warning_says_what_could_not_be_done() {
        let warning = Failure {
            stage: "diff".into(),
            kind: FailureKind::Transient,
            message: "git diff timed out".into(),
            secret_scan: None,
        };
        assert_eq!(
            warning_text(&warning),
            "Could not diff: git diff timed out."
        );
    }
}
