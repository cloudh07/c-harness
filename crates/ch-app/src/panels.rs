//! Read-only parts of the session screen. Each returns `None` when it has nothing to show.

use ch_core::{Diff, Failure, FailureKind, Landing, Notice, TurnDiff};
use ch_protocol::runner::Evidence;
use ch_ui::{Palette, Status};
use gpui_kit::{App, ClickEvent, Div, FontWeight, ParentElement, Styled, Window, div, rgb};

use crate::view_model::{
    check_outcome, check_passed, failure_text, first_chars, last_chars, pr_link_allowed,
    turn_diff_title, warning_text,
};
use crate::widgets::{
    Callout, MONO, Tone, button, callout, card, card_fill, mono_block, muted, on_ground,
};

/// Enough to read a diff or a long check log in the app; the full text stays in the worktree.
pub const SHOWN_CHARS: usize = 20_000;
const SHOWN_LOG_LINES: usize = 50;
const SHORT_COMMIT: usize = 12;

fn title(text: impl Into<gpui_kit::SharedString>) -> Div {
    div()
        .text_sm()
        .font_weight(FontWeight::SEMIBOLD)
        .child(text.into())
}

/// The kind of callout a failure is drawn as: one a person can fix is a warning, the rest errors.
fn failure_kind(kind: FailureKind) -> Callout {
    match kind {
        FailureKind::NeedsHuman => Callout::Warning,
        FailureKind::Transient | FailureKind::Permanent => Callout::Error,
    }
}

pub fn failure(p: Palette, failure: Option<&Failure>) -> Option<Div> {
    let failure = failure?;
    Some(callout(
        p,
        failure_kind(failure.kind),
        failure_text(failure),
    ))
}

pub fn warnings(p: Palette, warnings: &[Failure]) -> Option<Div> {
    if warnings.is_empty() {
        return None;
    }
    Some(
        div().flex().flex_col().gap_2().children(
            warnings
                .iter()
                .map(|w| callout(p, Callout::Warning, warning_text(w))),
        ),
    )
}

/// Notes the core leaves for the person. Their kind is an id for the code, so only the words
/// are shown.
pub fn notices(p: Palette, notices: &[Notice]) -> Option<Div> {
    if notices.is_empty() {
        return None;
    }
    Some(
        div().flex().flex_col().gap_2().children(
            notices
                .iter()
                .map(|n| callout(p, Callout::Note, n.message.clone())),
        ),
    )
}

pub fn evidence(p: Palette, runs: &[Evidence]) -> Option<Div> {
    if runs.is_empty() {
        return None;
    }
    let items = runs.iter().enumerate().map(|(i, run)| {
        let color = if check_passed(run) {
            p.status(Status::Done)
        } else {
            p.status(Status::Error)
        };
        let at = run
            .head
            .as_deref()
            .map(|head| format!(" at {}", first_chars(head, SHORT_COMMIT).0))
            .unwrap_or_default();
        let (tail, clipped) = last_chars(&run.output_tail, SHOWN_CHARS);
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(div().text_sm().font_family(MONO).child(run.command.clone()))
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(color))
                    .child(format!("{}{at}", check_outcome(run))),
            )
            .children(
                (!tail.is_empty()).then(|| mono_block(p, format!("check-{i}"), tail.to_string())),
            )
            .children(
                (run.truncated || clipped)
                    .then(|| muted(p, "Only the end of the output is shown.")),
            )
    });
    Some(card(p).child(title("Checks")).children(items))
}

pub fn diff(p: Palette, diff: Option<&Diff>) -> Option<Div> {
    let diff = diff?;
    let heading = format!("Diff against {}", diff.base);
    Some(diff_card(p, heading, "diff", "No changes yet.", diff))
}

/// The changes between two checkpoints, or from one to the working tree.
pub fn turn_diff(p: Palette, turn: Option<&TurnDiff>) -> Option<Div> {
    let turn = turn?;
    let heading = turn_diff_title(turn.from, turn.to);
    Some(diff_card(
        p,
        heading,
        "turn-diff",
        "No changes.",
        &turn.diff,
    ))
}

/// `id` keeps the two diff cards' scroll blocks apart.
fn diff_card(p: Palette, heading: String, id: &str, empty: &'static str, diff: &Diff) -> Div {
    let card = card(p).child(title(heading));
    if diff.patch.is_empty() {
        return card.child(muted(p, empty));
    }
    let (patch, clipped) = first_chars(&diff.patch, SHOWN_CHARS);
    card.children(
        (!diff.stat.is_empty()).then(|| mono_block(p, format!("{id}-stat"), diff.stat.clone())),
    )
    .child(mono_block(p, format!("{id}-patch"), patch.to_string()))
    .children(
        (diff.truncated || clipped)
            .then(|| muted(p, "The diff is cut short here. The worktree has all of it.")),
    )
}

pub fn landing(p: Palette, landing: Option<&Landing>, github_repo: &str) -> Option<Div> {
    let landing = landing?;
    let commit = first_chars(&landing.commit, SHORT_COMMIT).0;
    let link = landing.pull_request_url.clone().map(|url| {
        if pr_link_allowed(&url, github_repo) {
            let open = url.clone();
            div().flex().items_center().gap_2().child(
                on_ground(
                    button(p, "open-pr", "Open pull request", Tone::Primary, true),
                    p,
                    card_fill(p),
                )
                .on_click(
                    move |_: &ClickEvent, _: &mut Window, cx: &mut App| cx.open_url(&open),
                ),
            )
            .child(muted(p, url))
        } else {
            div().child(muted(
                p,
                format!("The runner returned {url}, which is not a pull request in {github_repo}, so it is not opened."),
            ))
        }
    });
    Some(
        card(p)
            .child(title("Landed"))
            .child(
                div()
                    .text_sm()
                    .child(format!("Pushed {commit} to {}.", landing.branch)),
            )
            .children(link)
            .children(
                landing
                    .pull_request_url
                    .is_none()
                    .then(|| muted(p, "No pull request was opened.")),
            ),
    )
}

pub fn log<'a>(p: Palette, lines: impl Iterator<Item = &'a str>) -> Option<Div> {
    let lines: Vec<&str> = lines.collect();
    if lines.is_empty() {
        return None;
    }
    let start = lines.len().saturating_sub(SHOWN_LOG_LINES);
    Some(card(p).child(title("Runner log")).child(mono_block(
        p,
        "runner-log",
        lines[start..].join("\n"),
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A warning asks the person to act; an error says the run itself went wrong.
    #[test]
    fn only_a_failure_a_person_can_clear_is_a_warning() {
        assert_eq!(failure_kind(FailureKind::NeedsHuman), Callout::Warning);
        assert_eq!(failure_kind(FailureKind::Transient), Callout::Error);
        assert_eq!(failure_kind(FailureKind::Permanent), Callout::Error);
    }
}
