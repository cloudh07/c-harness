//! One tool call the agent is holding until the person answers, drawn as the board's approval
//! card, and the settled line that takes its place once it is answered.
//!
//! The card reads top down: the risk chip and what the agent wants, why it matters, the tool's
//! own name when it comes from a connected server, the command or path it would touch, and the
//! answers. Exactly one answer is the primary button: approving once when the risk is low or
//! medium, denying when it is high or when denying is all the agent offered.

use ch_core::{ApprovalDecision, ApprovalRequest, Assessment, Risk, classify};
use ch_ui::cell_row::Risk as Level;
use ch_ui::{Palette, tokens};
use gpui_kit::base::{Button, SelectableText};
use gpui_kit::{
    ClickEvent, Context, Div, FontWeight, InteractiveElement, ParentElement, SharedString,
    Stateful, StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::assets::Icon;
use crate::parts::{chip, risk_chip};
use crate::session_view::SessionView;
use crate::thread_rows::{settled, typed};
use crate::widgets::{MONO, Tone, button, drop_shadows, on_ground};

/// The board's card: its inset from the column, padding, and the gap between its parts.
const MARGIN_X: f32 = 8.0;
const PAD: f32 = 14.0;
const GAP: f32 = 10.0;
/// Between the risk chip and the title, across and, once the title wraps, down.
const TOP_GAP_X: f32 = 10.0;
const TOP_GAP_Y: f32 = 6.0;
/// Between the chips that say where the call would run.
const CHIP_GAP: f32 = 6.0;
/// The command box's padding, and the height past which it scrolls.
const COMMAND_PAD_X: f32 = 12.0;
const COMMAND_PAD_Y: f32 = 8.0;
const COMMAND_MAX_H: f32 = 160.0;
/// Between the answers, and above them.
const ACTIONS_GAP: f32 = 8.0;
const ACTIONS_TOP: f32 = 2.0;

/// omp writes a shell call's details as this, then the command.
const COMMAND_PREFIX: &str = "Command: ";
const SHELL_TOOL: &str = "bash";
const EDIT_TOOLS: &[&str] = &["edit", "write", "apply_patch", "ast_edit"];
const LOOK_TOOLS: &[&str] = &["grep", "find", "ls"];

/// Why a request without an approve option shows only Deny.
pub const DENY_ONLY: &str =
    "The agent offered no way to approve this call, so it can only be denied.";
/// The settled line of a request the agent took back before the person answered.
const WITHDRAWN: &str = "The request was withdrawn before you answered";

/// The answers a card offers, in order, each with its tone. Exactly one is primary: the safe
/// answer for the risk. A high-risk call is never approved for the whole session from its card.
pub fn choices(
    risk: Risk,
    can_approve: bool,
    session_offered: bool,
) -> Vec<(ApprovalDecision, Tone)> {
    if !can_approve {
        return vec![(ApprovalDecision::Deny, Tone::Primary)];
    }
    if risk == Risk::High {
        return vec![
            (ApprovalDecision::ApproveOnce, Tone::Plain),
            (ApprovalDecision::Deny, Tone::Primary),
        ];
    }
    let session = session_offered.then_some((ApprovalDecision::ApproveForSession, Tone::Plain));
    [
        Some((ApprovalDecision::ApproveOnce, Tone::Primary)),
        session,
        Some((ApprovalDecision::Deny, Tone::Plain)),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// An answer's button: the key its element id starts with, and its words.
fn answer_words(decision: ApprovalDecision) -> (&'static str, &'static str) {
    match decision {
        ApprovalDecision::ApproveOnce => ("approve-once", "Approve once"),
        ApprovalDecision::ApproveForSession => ("approve-session", "Approve for this session"),
        ApprovalDecision::Deny => ("deny", "Deny"),
    }
}

/// What the agent wants, in the person's words rather than the tool's name.
fn title(tool: &str, from_mcp: bool) -> String {
    let wants = if from_mcp {
        "use a connected tool"
    } else if tool == "read" {
        "read a file"
    } else if LOOK_TOOLS.contains(&tool) {
        "look through the files"
    } else if EDIT_TOOLS.contains(&tool) {
        "change files"
    } else if tool == SHELL_TOOL {
        "run a shell command"
    } else {
        return format!("The agent wants to use {tool}");
    };
    format!("The agent wants to {wants}")
}

/// A risk reason, which reads as the end of "this call …", as a sentence of its own.
fn sentence(reason: &str) -> String {
    let body = if let Some(rest) = reason.strip_prefix("the ") {
        format!("The {rest}")
    } else if reason.starts_with("C-Harness") {
        reason.to_owned()
    } else if reason.starts_with("could not") {
        format!("C-Harness {reason}")
    } else {
        format!("It {reason}")
    };
    format!("{body}.")
}

/// The lines under the title. A call that can only be denied says so in place of its risk; a
/// low-risk call needs no reason. The policy's own reason, when it gave one, follows.
fn why(assessment: Assessment, can_approve: bool, policy: Option<&str>) -> Vec<String> {
    let risk = if !can_approve {
        Some(DENY_ONLY.to_owned())
    } else if assessment.risk == Risk::Low {
        None
    } else {
        Some(sentence(assessment.reason))
    };
    risk.into_iter().chain(policy.map(str::to_owned)).collect()
}

/// What the command box shows: a shell call's command without omp's label, or the details as
/// they came.
fn command_text<'a>(tool: &str, details: &'a str) -> &'a str {
    if tool == SHELL_TOOL {
        details.strip_prefix(COMMAND_PREFIX).unwrap_or(details)
    } else {
        details
    }
}

/// The level the risk chip shows for a risk.
fn level(risk: Risk) -> Level {
    match risk {
        Risk::Low => Level::Low,
        Risk::Medium => Level::Medium,
        Risk::High => Level::High,
    }
}

/// The line an answered request leaves in the thread: a check after an approval, a cross after
/// a denial, then who answered and at `at`, the time of day.
pub fn answered_line(p: Palette, decision: ApprovalDecision, at: &str) -> Div {
    let glyph = match decision {
        ApprovalDecision::ApproveOnce | ApprovalDecision::ApproveForSession => Icon::Check,
        ApprovalDecision::Deny => Icon::X,
    };
    settled(p, glyph, answered(decision, at))
}

/// The line a request leaves in the thread when the agent took it back before the person
/// answered.
pub fn withdrawn_line(p: Palette) -> Div {
    settled(p, Icon::Info, WITHDRAWN)
}

/// The settled line of an answered request, `at` being the time it was answered.
fn answered(decision: ApprovalDecision, at: &str) -> String {
    let what = match decision {
        ApprovalDecision::ApproveOnce => "Approved once",
        ApprovalDecision::ApproveForSession => "Approved for this session",
        ApprovalDecision::Deny => "Denied",
    };
    format!("{what} by you, {at}")
}

/// The card's box: raised over the thread, its parts in a column.
pub fn frame(p: Palette) -> Div {
    div()
        .mx(px(MARGIN_X))
        .p(px(PAD))
        .flex()
        .flex_col()
        .gap(px(GAP))
        .border_1()
        .border_color(rgb(p.border))
        .rounded(px(tokens::radius::CARD))
        .bg(rgb(p.elevated))
        .shadow(drop_shadows(&p.shadow))
}

/// The first line: the risk chip, when it leads, and what the agent wants.
pub fn top(lead: Option<Div>, title: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(px(TOP_GAP_X))
        .gap_y(px(TOP_GAP_Y))
        .children(lead)
        .child(
            typed(div(), tokens::text::UI)
                .font_weight(FontWeight::SEMIBOLD)
                .child(title.into()),
        )
}

/// One line of why the call matters.
pub fn why_line(p: Palette, text: impl Into<SharedString>) -> Div {
    typed(div(), tokens::text::UI)
        .text_color(rgb(p.text_muted))
        .child(text.into())
}

/// The row of chips that say where the call would run.
pub fn context_row() -> Div {
    div().flex().flex_wrap().gap(px(CHIP_GAP))
}

/// The command or path the call would touch, as it would run. Long details scroll.
pub fn command(p: Palette, id: &str, text: impl Into<SharedString>) -> Stateful<Div> {
    typed(div(), tokens::text::MONO)
        .id(SharedString::from(format!("approval-command-{id}")))
        .max_h(px(COMMAND_MAX_H))
        .overflow_y_scroll()
        .px(px(COMMAND_PAD_X))
        .py(px(COMMAND_PAD_Y))
        .rounded(px(tokens::radius::CONTROL))
        .bg(rgb(p.surface))
        .font_family(MONO)
        .child(SelectableText::new("command", text.into()))
}

/// The answers, each a button `attach` makes do something. The card does not take focus, so a
/// key meant for the prompt never answers a request.
pub fn actions<'a>(
    p: Palette,
    id: &str,
    answers: impl IntoIterator<Item = (ApprovalDecision, Tone, &'a str)>,
    attach: &impl Fn(Button, ApprovalDecision) -> Button,
) -> Div {
    let buttons = answers.into_iter().map(|(decision, tone, words)| {
        let (key, _) = answer_words(decision);
        let shown = on_ground(
            button(p, format!("{key}-{id}"), words.to_owned(), tone, true),
            p,
            p.elevated,
        );
        attach(shown, decision)
    });
    div()
        .flex()
        .flex_wrap()
        .gap(px(ACTIONS_GAP))
        .pt(px(ACTIONS_TOP))
        .children(buttons)
}

/// The card for `request`, its buttons made to answer by `attach`.
pub fn card_face(
    p: Palette,
    request: &ApprovalRequest,
    attach: &impl Fn(Button, ApprovalDecision) -> Button,
) -> Div {
    let assessment = classify(request);
    let id = request.id();
    let lead = risk_chip(
        SharedString::from(format!("approval-risk-{id}")),
        p,
        level(assessment.risk),
    );
    // A connected tool's title says only that it is one, so its own name shows as a chip.
    let tool = request
        .from_mcp()
        .then(|| context_row().child(chip(p, None, request.tool().to_owned())));
    let shown = command_text(request.tool(), request.details());
    let answers = choices(
        assessment.risk,
        request.can_approve(),
        request.approve_for_session_label().is_some(),
    )
    .into_iter()
    .map(|(decision, tone)| (decision, tone, answer_words(decision).1));
    frame(p)
        .child(top(Some(lead), title(request.tool(), request.from_mcp())))
        .children(
            why(assessment, request.can_approve(), request.reason())
                .into_iter()
                .map(|line| why_line(p, line)),
        )
        .children(tool)
        .children((!shown.is_empty()).then(|| command(p, id, shown.to_owned())))
        .child(actions(p, id, answers, attach))
}

/// The card in a live session: each button answers through [`SessionView::answer`].
pub fn approval_card(p: Palette, request: &ApprovalRequest, cx: &Context<SessionView>) -> Div {
    let id = request.id().to_owned();
    card_face(p, request, &|shown: Button, decision| {
        let id = id.clone();
        shown.on_click(
            cx.listener(move |this: &mut SessionView, _: &ClickEvent, _, cx| {
                this.answer(&id, decision, cx);
            }),
        )
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn request(title: &str, options: &[&str]) -> ApprovalRequest {
        ApprovalRequest::parse(&json!({
            "type": "extension_ui_request",
            "method": "select",
            "id": "req-1",
            "title": title,
            "options": options,
        }))
        .expect("an approval")
    }

    fn primaries(list: &[(ApprovalDecision, Tone)]) -> usize {
        list.iter()
            .filter(|(_, tone)| *tone == Tone::Primary)
            .count()
    }

    #[test]
    fn low_and_medium_put_approve_once_first_and_keep_the_session_answer() {
        for risk in [Risk::Low, Risk::Medium] {
            assert_eq!(
                choices(risk, true, true),
                [
                    (ApprovalDecision::ApproveOnce, Tone::Primary),
                    (ApprovalDecision::ApproveForSession, Tone::Plain),
                    (ApprovalDecision::Deny, Tone::Plain),
                ]
            );
            assert_eq!(
                choices(risk, true, false),
                [
                    (ApprovalDecision::ApproveOnce, Tone::Primary),
                    (ApprovalDecision::Deny, Tone::Plain),
                ]
            );
        }
    }

    #[test]
    fn high_risk_makes_deny_the_primary_and_drops_the_session_answer() {
        assert_eq!(
            choices(Risk::High, true, true),
            [
                (ApprovalDecision::ApproveOnce, Tone::Plain),
                (ApprovalDecision::Deny, Tone::Primary),
            ]
        );
    }

    #[test]
    fn a_call_that_cannot_be_approved_offers_only_deny() {
        for risk in [Risk::Low, Risk::Medium, Risk::High] {
            assert_eq!(
                choices(risk, false, true),
                [(ApprovalDecision::Deny, Tone::Primary)]
            );
        }
    }

    #[test]
    fn every_card_has_exactly_one_primary_and_no_danger_button() {
        for risk in [Risk::Low, Risk::Medium, Risk::High] {
            for can_approve in [true, false] {
                for session in [true, false] {
                    let list = choices(risk, can_approve, session);
                    assert_eq!(primaries(&list), 1, "{risk:?} {can_approve} {session}");
                    assert!(list.iter().all(|(_, tone)| *tone != Tone::Danger));
                }
            }
        }
    }

    #[test]
    fn the_title_names_what_the_agent_wants_in_plain_words() {
        assert_eq!(title("read", false), "The agent wants to read a file");
        for tool in LOOK_TOOLS {
            assert_eq!(
                title(tool, false),
                "The agent wants to look through the files"
            );
        }
        for tool in EDIT_TOOLS {
            assert_eq!(title(tool, false), "The agent wants to change files");
        }
        assert_eq!(
            title("bash", false),
            "The agent wants to run a shell command"
        );
        assert_eq!(
            title("mcp__tracker__create_issue", true),
            "The agent wants to use a connected tool"
        );
        assert_eq!(
            title("read", true),
            "The agent wants to use a connected tool"
        );
        assert_eq!(title("python", false), "The agent wants to use python");
    }

    #[test]
    fn every_risk_reason_reads_as_a_sentence() {
        let cases = [
            (
                "the agent cut the details short, so part of the call is not shown",
                "The agent cut the details short, so part of the call is not shown.",
            ),
            (
                "C-Harness does not know what this tool can do",
                "C-Harness does not know what this tool can do.",
            ),
            (
                "could not read the command",
                "C-Harness could not read the command.",
            ),
            (
                "touches SSH keys, git hooks or git configuration",
                "It touches SSH keys, git hooks or git configuration.",
            ),
            (
                "changes files in the workspace",
                "It changes files in the workspace.",
            ),
            (
                "runs a tool from an MCP server",
                "It runs a tool from an MCP server.",
            ),
            ("deletes files recursively", "It deletes files recursively."),
            (
                "runs a shell command over several lines",
                "It runs a shell command over several lines.",
            ),
        ];
        for (reason, said) in cases {
            assert_eq!(sentence(reason), said);
        }
    }

    #[test]
    fn why_follows_the_classifier_and_the_policy() {
        let read = request("Allow tool: read\nsrc/lib.rs", &["Approve Once", "Deny"]);
        assert_eq!(
            why(classify(&read), true, read.reason()),
            Vec::<String>::new()
        );

        let rm = request(
            "Allow tool: bash\nCommand: rm -rf ../target/debug",
            &["Approve Once", "Deny"],
        );
        assert_eq!(
            why(classify(&rm), rm.can_approve(), rm.reason()),
            ["It deletes files recursively."]
        );

        let unknown = request(
            "Allow tool: python\nReason: the policy asks first\nprint(1)",
            &["Approve Once", "Deny"],
        );
        assert_eq!(
            why(classify(&unknown), unknown.can_approve(), unknown.reason()),
            [
                "C-Harness does not know what this tool can do.",
                "the policy asks first",
            ]
        );
    }

    #[test]
    fn a_call_that_can_only_be_denied_says_so_in_place_of_its_risk() {
        let tool = request(
            "Allow tool: mcp__tracker__create_issue\nOrigin: MCP server tool",
            &["Deny"],
        );
        assert!(!tool.can_approve());
        assert_eq!(why(classify(&tool), tool.can_approve(), None), [DENY_ONLY]);
        assert_eq!(
            choices(classify(&tool).risk, tool.can_approve(), false),
            [(ApprovalDecision::Deny, Tone::Primary)]
        );
    }

    #[test]
    fn the_command_box_shows_a_shell_command_without_its_label() {
        assert_eq!(
            command_text("bash", "Command: cargo test -p ch-app restore"),
            "cargo test -p ch-app restore"
        );
        assert_eq!(command_text("bash", "cargo test"), "cargo test");
        assert_eq!(
            command_text("read", "Command: is part of this path"),
            "Command: is part of this path"
        );
        assert_eq!(command_text("read", ""), "");
    }

    #[test]
    fn the_risk_chip_matches_the_classifier() {
        assert_eq!(level(Risk::Low), Level::Low);
        assert_eq!(level(Risk::Medium), Level::Medium);
        assert_eq!(level(Risk::High), Level::High);
    }

    #[test]
    fn an_answered_request_says_who_answered_and_when() {
        assert_eq!(
            answered(ApprovalDecision::ApproveOnce, "14:02"),
            "Approved once by you, 14:02"
        );
        assert_eq!(
            answered(ApprovalDecision::ApproveForSession, "14:02"),
            "Approved for this session by you, 14:02"
        );
        assert_eq!(
            answered(ApprovalDecision::Deny, "14:02"),
            "Denied by you, 14:02"
        );
    }

    #[test]
    fn each_answer_has_its_own_key_and_words() {
        let all = [
            ApprovalDecision::ApproveOnce,
            ApprovalDecision::ApproveForSession,
            ApprovalDecision::Deny,
        ]
        .map(answer_words);
        assert_eq!(
            all,
            [
                ("approve-once", "Approve once"),
                ("approve-session", "Approve for this session"),
                ("deny", "Deny"),
            ]
        );
    }
}
