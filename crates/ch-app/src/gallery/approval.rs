//! The approval page: the board's approval card when the risk is low, when it is high, and when
//! the agent offered only Deny; the board's proposal for a card that names where the call would
//! run; and the lines that settle a card once it is answered.

use ch_core::{ApprovalDecision, ApprovalRequest};
use ch_ui::Palette;
use ch_ui::cell_row::Risk as Level;
use gpui_kit::base::Button;
use gpui_kit::{Div, ParentElement, Stateful, Styled, div, px};
use serde_json::json;

use super::{core_figure, figure, side, specs};
use crate::approval_card::{
    WITHDRAWN, actions, answered, card_face, command, context_row, frame, top, why_line,
};
use crate::assets::Icon;
use crate::parts::{chip, risk_chip};
use crate::thread_rows::settled;
use crate::widgets::{Tone, eyebrow};

/// Wide enough for a card to sit as it does in the thread's column.
const SPECIMEN: f32 = 520.0;
/// The time the board's settled lines were answered at.
const AT: &str = "14:02";

/// One of the board's cards, as omp would ask for it.
struct Specimen {
    caption: &'static str,
    title: &'static str,
    options: &'static [&'static str],
}

/// The board's three cards in its order.
const SPECIMENS: [Specimen; 3] = [
    Specimen {
        caption: "Low risk: Approve once is the primary answer",
        title: "Allow tool: read\ncrates/ch-app/src/driver/restore.rs",
        options: &["Approve Once", "Approve read for this session", "Deny"],
    },
    Specimen {
        caption: "High risk: Deny is the primary answer, and the session-wide answer is not offered",
        title: "Allow tool: bash\nCommand: rm -rf ../target/debug",
        options: &["Approve Once", "Approve bash for this session", "Deny"],
    },
    Specimen {
        caption: "Deny only: the agent offered no way to approve; the tool's name shows as a chip",
        title: "Allow tool: mcp__tracker__create_issue\nOrigin: MCP server tool",
        options: &["Deny"],
    },
];

/// The request a specimen stands for, read the way a live session reads omp's frame.
fn request(index: usize, specimen: &Specimen) -> Option<ApprovalRequest> {
    ApprovalRequest::parse(&json!({
        "type": "extension_ui_request",
        "method": "select",
        "id": format!("specimen-{index}"),
        "title": specimen.title,
        "options": specimen.options,
    }))
}

/// Buttons on this page are left as they are drawn: nothing to answer.
fn shown(button: Button, _: ApprovalDecision) -> Button {
    button
}

pub(super) fn column(id: &'static str, p: Palette) -> Stateful<Div> {
    side(id, p)
        .child(eyebrow(p, "Approval card"))
        .child(cards(p))
        .child(eyebrow(p, "Proposal"))
        .child(figure(
            p,
            div().w(px(SPECIMEN)).child(proposal(p)),
            "The board's open proposal: where the call would run, and answers that name the verb",
        ))
        .child(eyebrow(p, "Answered"))
        .child(answers(p))
}

fn cards(p: Palette) -> Div {
    (0usize..)
        .zip(SPECIMENS.iter())
        .filter_map(|(i, specimen)| Some((request(i, specimen)?, specimen.caption)))
        .fold(specs(), |line, (request, caption)| {
            let body = div().w(px(SPECIMEN)).child(card_face(p, &request, &shown));
            line.child(figure(p, body, caption))
        })
}

/// The board's alternative card: the risk chip sits with where the call would run, and each
/// answer names what it does.
fn proposal(p: Palette) -> Div {
    let answers = [
        (
            ApprovalDecision::ApproveOnce,
            Tone::Primary,
            "Run command once",
        ),
        (
            ApprovalDecision::ApproveForSession,
            Tone::Plain,
            "Approve for this session",
        ),
        (ApprovalDecision::Deny, Tone::Plain, "Deny command"),
    ];
    frame(p)
        .child(top(None, "The agent asks to run a shell command"))
        .child(why_line(
            p,
            "It wants to check that the restore tests pass after the change.",
        ))
        .child(
            context_row()
                .child(chip(p, None, "c-harness"))
                .child(chip(p, None, "fix/restore-order"))
                .child(risk_chip("proposal-risk", p, Level::Low))
                .child(chip(p, None, "Session working copy")),
        )
        .child(command(p, "proposal", "cargo test -p ch-app restore"))
        .child(actions(p, "proposal", answers, &shown))
}

/// The lines a card leaves in the thread once it is answered or taken back.
fn answers(p: Palette) -> Div {
    let line = |glyph, decision| settled(p, glyph, answered(decision, AT));
    specs()
        .child(figure(
            p,
            line(Icon::Check, ApprovalDecision::ApproveOnce),
            "Approved once",
        ))
        .child(figure(
            p,
            line(Icon::Check, ApprovalDecision::ApproveForSession),
            "Approved for the session",
        ))
        .child(figure(p, line(Icon::X, ApprovalDecision::Deny), "Denied"))
        .child(core_figure(
            p,
            settled(p, Icon::Info, WITHDRAWN),
            "Withdrawn by the agent",
        ))
}

#[cfg(test)]
mod tests {
    use ch_core::{Risk, classify};

    use super::*;

    #[test]
    fn every_specimen_reads_as_an_approval() {
        let read: Vec<_> = (0usize..)
            .zip(SPECIMENS.iter())
            .filter_map(|(i, s)| request(i, s))
            .collect();
        assert_eq!(read.len(), SPECIMENS.len());
    }

    #[test]
    fn the_specimens_are_the_boards_low_high_and_deny_only_cards() {
        let read: Vec<_> = (0usize..)
            .zip(SPECIMENS.iter())
            .filter_map(|(i, s)| request(i, s))
            .collect();
        let risks: Vec<Risk> = read.iter().map(|r| classify(r).risk).collect();
        assert_eq!(risks, [Risk::Low, Risk::High, Risk::Medium]);
        let approvable: Vec<bool> = read.iter().map(ApprovalRequest::can_approve).collect();
        assert_eq!(approvable, [true, true, false]);
        assert!(read[0].approve_for_session_label().is_some());
    }
}
