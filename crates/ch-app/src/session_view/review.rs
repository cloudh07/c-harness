//! The inspector on the right: tabs for what changed, the checks and the checkpoints, with the
//! land pinned under them.

mod checklist;
mod checkpoints;

use std::time::Duration;

use ch_core::{Diff, Landing};
use ch_protocol::runner::SecretScan;
use ch_ui::ring::SM;
use ch_ui::tokens::space;
use ch_ui::{Palette, Status};
use gpui_kit::base::Button;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    Animation, AnimationElement, AnimationExt, App, ClickEvent, Context, Div, InteractiveElement,
    ParentElement, SharedString, StatefulInteractiveElement, Styled, Window, div, ease_out_quint,
    px, relative, rgb,
};

use super::{Live, OpenSettings, Phase, SessionView};
use crate::assets::{Icon, icon};
use crate::frame::{self, Panel};
use crate::inspector::{self, Tab};
use crate::resize;
use crate::ring::in_flight;
use crate::view_model::{
    LAND_STAGE, REFRESH_DIFF, SHOW_DIFF, check_outcome, check_passed, checklist, context_label,
    diff_totals, elide_middle, first_chars, pr_link_allowed, secret_rows, usage_label,
};
use crate::widgets::{
    Face, MONO, Run, Tone, busy_button, button, drop_shadows, eyebrow, icon_text_button, muted,
    on_ground,
};

const SHOWN_CHECKS: usize = 6;
const SHOWN_SECRETS: usize = 6;
/// Characters of `path:line` a finding row shows before it drops the middle, so the line number
/// stays in view.
const PLACE_LIMIT: usize = 34;
/// What a land changes fades in, so the change in the panel reads as the answer to the click.
/// GPUI shows the end state at once when reduce motion is set.
const FADE: Duration = Duration::from_millis(200);
/// Faded parts start this visible, so reading them never waits on the fade.
const FADE_FLOOR: f32 = 0.25;
const SHORT_COMMIT: usize = 12;
const ROW_ICON: f32 = 14.0;
/// The most of the panel's height the pinned land takes; past it the land scrolls on its own.
const LAND_SHARE: f32 = 0.5;
/// Narrower than this, the inspector has shut and is not drawn.
const SHUT: f32 = 0.5;
const CHECKPOINTS_OFF: &str = "Checkpoints are off for this session.";

impl SessionView {
    /// The inspector in its frame. Docked, it is a column beside the thread; in a window too
    /// narrow for both, under the doc's 1100 px or where the thread would drop under its minimum,
    /// it floats over the thread's right side with a shadow. While the session is live it slides
    /// open and shut on the panel spring; once the session stops being live it goes at once. Its
    /// left edge is a handle.
    pub(super) fn inspector(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<Div> {
        let live = match &self.phase {
            Phase::Live(live) => Some(live),
            _ => None,
        };
        let widths = resize::widths(cx);
        let sidebar = frame::sidebar_shown(widths, resize::rail(cx));
        let viewport = f32::from(window.viewport_size().width);
        let place = frame::placement(viewport, sidebar, widths.inspector);
        let open = resize::inspector_open(live.is_some() && self.review_open, window, cx);
        let shown = resize::open_width(place.width, open);
        let live = live.filter(|_| shown > SHUT)?;
        let p = self.palette;
        let edge = &self.inspector_edge;
        let handle = resize::handle(Panel::Inspector, p, edge, place.width, place.limit, window);
        // The panel keeps its full width and is pinned to the frame's right edge, so opening
        // slides it in from the side instead of reflowing what is inside.
        let column = div()
            .relative()
            .flex()
            .flex_none()
            .justify_end()
            .h_full()
            .w(px(shown))
            .overflow_hidden()
            .child(self.review_panel(live, cx).w(px(place.width)))
            .child(handle);
        Some(column.when(place.floating, |column| {
            column
                .absolute()
                .top_0()
                .bottom_0()
                .right_0()
                .shadow(drop_shadows(&p.shadow))
        }))
    }

    fn review_panel(&self, live: &Live, cx: &mut Context<Self>) -> Div {
        let p = self.palette;
        let pane = match self.tab {
            Tab::Changes => self.changes(live, cx),
            Tab::Checks => self.checks(live, cx),
            Tab::Checkpoints => self
                .checkpoints_section(live, cx)
                .unwrap_or_else(|| pane().child(muted(p, CHECKPOINTS_OFF))),
        };
        div()
            .flex()
            .flex_col()
            .flex_none()
            .h_full()
            .bg(rgb(pane_fill(p)))
            .child(inspector::tab_bar(self.tabs.clone()))
            .child(
                div()
                    .id("inspector-pane")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(pane),
            )
            .child(
                div()
                    .id("land-foot")
                    .flex_none()
                    .max_h(relative(LAND_SHARE))
                    .overflow_y_scroll()
                    .border_t_1()
                    .border_color(rgb(p.border))
                    .child(self.land_section(live, cx)),
            )
    }

    /// The diff as the board's file cards, the button that asks for it again, and the details
    /// the top bar leaves out.
    fn changes(&self, live: &Live, cx: &mut Context<Self>) -> Div {
        let p = self.palette;
        let diff = live.driver.session().last_diff();
        let label = if diff.is_some() {
            REFRESH_DIFF
        } else {
            SHOW_DIFF
        };
        let ask = icon_text_button(
            p,
            "diff",
            Icon::FileDiff,
            label,
            Tone::Plain,
            live.driver.can_review(),
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.diff(cx)));
        div()
            .flex()
            .flex_col()
            .child(self.diff_cards(diff))
            .child(
                start(p, ask)
                    .px(px(space::PANEL_PADDING))
                    .pb(px(space::PANEL_PADDING)),
            )
            .child(
                session_details(p, live)
                    .border_t_1()
                    .border_color(rgb(p.border)),
            )
    }

    fn diff_cards(&self, diff: Option<&Diff>) -> Div {
        let p = self.palette;
        let Some(diff) = diff else {
            return pane().child(muted(p, "No diff yet."));
        };
        if diff.patch.is_empty() {
            return pane().child(muted(p, format!("No changes against {}.", diff.base)));
        }
        let files = self.parsed.files(&diff.patch);
        // git's stat counts the files a cut patch lost; the cards only know what they read.
        let totals = diff_totals(&diff.stat).unwrap_or_else(|| inspector::totals_of(&files));
        inspector::changes(p, totals, &files).children(
            diff.truncated
                .then(|| inspector::note(p, inspector::CUT_SHORT)),
        )
    }

    fn checks(&self, live: &Live, cx: &mut Context<Self>) -> Div {
        let p = self.palette;
        let runs = live.driver.session().evidence();
        let has_check = !self.settings.verify.trim().is_empty();
        let skipped = runs.len().saturating_sub(SHOWN_CHECKS);
        let rows = runs[skipped..].iter().rev().map(|run| {
            let (glyph, status) = if check_passed(run) {
                (Icon::CircleCheck, Status::Done)
            } else {
                (Icon::CircleX, Status::Error)
            };
            div()
                .flex()
                .items_start()
                .gap_2()
                .child(icon(glyph, px(ROW_ICON), p.status(status)))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .text_xs()
                                .font_family(MONO)
                                .truncate()
                                .child(run.command.clone()),
                        )
                        .child(muted(p, check_outcome(run))),
                )
        });
        let empty = if has_check {
            "No checks have run yet."
        } else {
            "No check command is set."
        };
        let action = if has_check {
            icon_text_button(
                p,
                "verify",
                Icon::ListChecks,
                "Run checks",
                Tone::Plain,
                live.driver.can_review(),
            )
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.verify(cx)))
        } else {
            icon_text_button(p, "add-check", Icon::Plus, "Add a check", Tone::Plain, true)
                .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(OpenSettings)))
        };
        pane()
            .children(runs.is_empty().then(|| muted(p, empty)))
            .children(rows)
            .child(start(p, action))
    }

    fn land_section(&self, live: &Live, cx: &mut Context<Self>) -> Div {
        let p = self.palette;
        let driver = &live.driver;
        let section = section(p, "Land");
        if let Some(landing) = driver.session().landing() {
            return section.child(landed(p, landing, &self.settings.github_repo));
        }
        let session = driver.session();
        let list = checklist(
            &self.settings,
            &live.session,
            &live.first_prompt,
            session.evidence(),
            session.current_diff(),
            session.failure(),
            driver.runner_block(),
        );
        let can_land = driver.can_land() && list.blocked().is_none();
        let refused = session
            .failure()
            .filter(|failure| failure.stage == LAND_STAGE)
            .and_then(|failure| failure.secret_scan.as_ref());
        let landing = driver.landing();
        // One ring for each thing in flight: a land turns in its own button, and a stop the
        // button did not start turns beside the line that names it.
        let note = if landing {
            Some(muted(
                p,
                "Landing. The agent stops and any diff finishes first, then the runner commits \
                 and pushes.",
            ))
        } else if driver.stopping() {
            Some(in_flight(p, SM, "Stopping the agent.").text_xs())
        } else if !driver.closed() && !driver.can_land() && driver.runner_block().is_none() {
            // The checklist can pass while the agent still works, so say why Land waits.
            Some(muted(
                p,
                "Land is off until the session is ready for review.",
            ))
        } else {
            None
        };
        // While landing the button shows the ring and the verb in the width it had, and drops
        // the click, so a second landing cannot start.
        let land = busy_button(
            p,
            "land",
            &Face::icon(Icon::GitPullRequest, "Land and open PR"),
            "Landing",
            Tone::Primary,
            Run::of(can_land, landing),
        )
        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.land(cx)));
        let settings = (!self.settings.land_problems().is_empty()).then(|| {
            start(
                p,
                button(p, "land-settings", "Open Settings", Tone::Plain, true)
                    .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(OpenSettings))),
            )
        });
        section
            .child(checklist::checklist_rows(p, &list))
            .children(settings)
            .children(refused.map(|scan| self.secret_findings(scan, can_land, cx)))
            .child(checklist::pr_preview(p, &list))
            .child(on_ground(land, p, pane_fill(p)).w_full().justify_center())
            .children(note)
    }

    /// What the secret scan found in a refused land: where each hit is and what it looks like,
    /// never the value, and the way past it for a change the person has checked.
    fn secret_findings(
        &self,
        scan: &SecretScan,
        can_land: bool,
        cx: &mut Context<Self>,
    ) -> AnimationElement<Div> {
        let p = self.palette;
        let (rows, hidden) = secret_rows(scan, SHOWN_SECRETS);
        let summary = if scan.too_large {
            "The change is too large to scan for secrets, so nothing was landed."
        } else {
            "These added lines look like secrets, so nothing was landed."
        };
        let rows = rows.into_iter().map(|row| {
            div()
                .flex()
                .items_start()
                .gap_2()
                .child(icon(
                    Icon::CircleAlert,
                    px(ROW_ICON),
                    p.status(Status::NeedsYou),
                ))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .text_xs()
                                .font_family(MONO)
                                .truncate()
                                .child(elide_middle(&row.place, PLACE_LIMIT)),
                        )
                        .child(muted(p, row.kind)),
                )
        });
        let tree = scan.tree.clone();
        let land_anyway = icon_text_button(
            p,
            "land-anyway",
            Icon::ShieldAlert,
            "Land anyway",
            Tone::Danger,
            can_land,
        )
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            this.land_anyway(tree.clone(), cx);
        }));
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(muted(p, summary))
            .children(rows)
            .children((hidden > 0).then(|| muted(p, format!("{hidden} more not listed."))))
            .child(start(p, land_anyway))
            .child(muted(
                p,
                "Lands this exact change. Edit it and the scan runs again.",
            ))
            .with_animation(
                SharedString::from(format!("secret-findings-{}", scan.tree)),
                Animation::new(FADE).with_easing(ease_out_quint()),
                |findings, delta| findings.opacity(FADE_FLOOR + (1.0 - FADE_FLOOR) * delta),
            )
    }
}

/// One stack of rows in the inspector, padded like the board's panel.
fn pane() -> Div {
    div().flex().flex_col().gap_2().p(px(space::PANEL_PADDING))
}

/// A pane under a heading, for the parts a tab does not already name.
fn section(p: Palette, title: &'static str) -> Div {
    pane().child(eyebrow(p, title))
}

/// Keeps a button at its own width inside a column that would stretch it, with its focus ring's
/// gap in the inspector's fill.
fn start(p: Palette, button: Button) -> Div {
    div().flex().child(on_ground(button, p, pane_fill(p)))
}

/// The inspector's fill. Its buttons leave their focus ring's gap in it, since the ring paints
/// that gap rather than letting the pane show through.
const fn pane_fill(p: Palette) -> u32 {
    p.surface
}

fn landed(p: Palette, landing: &Landing, github_repo: &str) -> Div {
    let commit = first_chars(&landing.commit, SHORT_COMMIT).0;
    let link = match landing.pull_request_url.clone() {
        Some(url) if pr_link_allowed(&url, github_repo) => {
            let open = url.clone();
            div()
                .flex()
                .flex_col()
                .items_start()
                .gap_1()
                .child(
                    on_ground(
                        icon_text_button(
                            p,
                            "open-pr",
                            Icon::ExternalLink,
                            "Open pull request",
                            Tone::Primary,
                            true,
                        ),
                        p,
                        pane_fill(p),
                    )
                    .on_click(
                        move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                            cx.open_url(&open);
                        },
                    ),
                )
                .child(muted(p, url).w_full().truncate())
        }
        Some(url) => muted(
            p,
            format!(
                "The runner returned {url}, which is not a pull request in {github_repo}, so \
                 it is not opened."
            ),
        ),
        None => muted(p, "No pull request was opened."),
    };
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .text_sm()
                .child(icon(Icon::GitCommit, px(ROW_ICON), p.status(Status::Done)))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .child(format!("Pushed {commit} to {}", landing.branch)),
                ),
        )
        .child(link)
}

/// What the top bar leaves out: where the session runs, the folder it writes in, the token
/// counts and the full context reading.
fn session_details(p: Palette, live: &Live) -> Div {
    let item = |label: &'static str, value: String| {
        div()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .child(muted(p, label))
            .child(div().text_xs().font_family(MONO).child(value))
    };
    let sandbox = live.place.sandbox_label();
    let totals = live.driver.usage().totals();
    section(p, "Session")
        .child(item("ID", live.session.clone()))
        .children((!live.version.is_empty()).then(|| item("Runner", live.version.clone())))
        .children((!sandbox.is_empty()).then(|| item("Runs on", sandbox)))
        .children(
            live.place
                .folder(live.worktree.as_deref())
                .map(|folder| item("Folder", folder)),
        )
        .children(usage_label(&totals).map(|usage| item("Usage", usage)))
        .children(context_label(live.driver.context()).map(|context| item("Context", context)))
}

#[cfg(test)]
mod tests {
    use super::pane_fill;

    #[test]
    fn the_inspector_is_its_own_ground_in_both_themes() {
        for p in [ch_ui::LIGHT, ch_ui::DARK] {
            assert_ne!(
                pane_fill(p),
                p.bg,
                "a ring grounded on the window would show a seam"
            );
            assert_eq!(pane_fill(p), p.surface);
        }
    }
}
