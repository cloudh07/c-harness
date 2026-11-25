//! What the session screen says about a failure.

use ch_core::{Failure, FailureKind};
use ch_protocol::runner::SecretScan;

const TRANSIENT_HINT: &str = "The provider may accept it later. Send the prompt again to retry.";
const NEEDS_HUMAN_HINT: &str =
    "Check the provider key, the account or omp's cost cap, then send the prompt again.";
const SECRETS_HINT: &str = "Remove them and land again. If each one is safe to publish, choose \
     Land anyway in the review panel.";
const TOO_LARGE_HINT: &str = "Make the change smaller, or choose Land anyway in the review panel \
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

/// A failure banner: what happened, the error or what to do next, and a hint when both are needed.
#[derive(Debug, PartialEq, Eq)]
pub struct FailureText {
    pub title: String,
    pub body: String,
    pub hint: Option<&'static str>,
}

/// The words a banner uses for a runner stage. Most stage names already read as words.
fn stage_label(stage: &str) -> &str {
    match stage {
        "repo" => "the repository check",
        other => other,
    }
}

pub fn failure_text(failure: &Failure) -> FailureText {
    let stage = stage_label(&failure.stage);
    let (title, body, hint) = match failure.kind {
        FailureKind::Transient => (
            format!("Gave up: {}", failure.message),
            TRANSIENT_HINT.to_owned(),
            None,
        ),
        FailureKind::NeedsHuman => match &failure.secret_scan {
            Some(scan) if scan.too_large => (
                "Too large to scan for secrets".to_owned(),
                failure.message.clone(),
                Some(TOO_LARGE_HINT),
            ),
            Some(_) => (
                "Possible secrets in this change".to_owned(),
                failure.message.clone(),
                Some(SECRETS_HINT),
            ),
            None => (
                format!("Action needed during {stage}"),
                failure.message.clone(),
                Some(NEEDS_HUMAN_HINT),
            ),
        },
        FailureKind::Permanent => (
            format!("Failed during {stage}"),
            failure.message.clone(),
            None,
        ),
    };
    FailureText { title, body, hint }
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
        assert_eq!(text.title, "Possible secrets in this change");
        assert!(text.body.contains("a.ts:3"), "{}", text.body);
        assert_eq!(text.hint, Some(SECRETS_HINT));
    }

    #[test]
    fn a_change_too_large_to_scan_says_so_and_how_to_land_it() {
        let text = failure_text(&refused_land(scan(Vec::new(), 0, true)));
        assert_eq!(text.title, "Too large to scan for secrets");
        assert_eq!(text.hint, Some(TOO_LARGE_HINT));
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
        let text = failure_text(&failure(FailureKind::Transient));
        assert_eq!(text.title, "Gave up: 529 overloaded");
        assert_eq!(
            text.body, TRANSIENT_HINT,
            "the error is in the title already"
        );
        assert_eq!(text.hint, None);
    }

    #[test]
    fn a_failure_that_needs_a_person_says_what_to_check() {
        let text = failure_text(&failure(FailureKind::NeedsHuman));
        assert_eq!(text.title, "Action needed during prompt");
        assert_eq!(text.body, "529 overloaded");
        assert_eq!(text.hint, Some(NEEDS_HUMAN_HINT));
    }

    #[test]
    fn a_permanent_failure_offers_no_retry() {
        let text = failure_text(&failure(FailureKind::Permanent));
        assert_eq!(
            text,
            FailureText {
                title: "Failed during prompt".into(),
                body: "529 overloaded".into(),
                hint: None,
            }
        );
    }

    #[test]
    fn a_failed_repository_check_is_named_in_words() {
        let repo = Failure {
            stage: "repo".into(),
            kind: FailureKind::Permanent,
            message: "git rev-parse HEAD did not finish within 30 seconds.".into(),
            secret_scan: None,
        };
        assert_eq!(
            failure_text(&repo).title,
            "Failed during the repository check"
        );
    }
}
