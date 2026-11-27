//! The top bar above the thread, filled from the session. The bar itself lives in
//! [`crate::top_bar`], which the gallery draws too.

use std::path::Path;

use gpui_kit::{ClickEvent, Context, Div, IntoElement};

use super::{Phase, SessionView};
use crate::top_bar::{
    Bar, Cost, export_button, inspector_button, standing, stop_button, stop_run, top_bar,
};
use crate::view_model::{Place, context_line, cost_label};

/// The prefix of the bar's element ids.
const ID: &str = "top-bar";

impl SessionView {
    pub(super) fn header(&self, cx: &mut Context<Self>) -> Div {
        let p = self.palette;
        let (failure, context, cost) = match &self.phase {
            Phase::Live(live) => {
                let driver = &live.driver;
                let totals = driver.usage().totals();
                let cost = cost_label(&totals, self.settings.cost_cap_cents).map(|text| Cost {
                    text,
                    capped: driver.cap_hit().is_some(),
                });
                (
                    driver.session().failure().map(|f| f.kind),
                    context_line(driver.context()),
                    cost,
                )
            }
            _ => (None, None, None),
        };
        let (mark, status) = standing(self.state(), failure, self.disconnected());
        let bar = Bar {
            mark,
            title: self.title().into(),
            status,
            context,
            cost,
        };
        let stop = stop_run(self.composer_status()).map(|run| {
            stop_button(ID, p, run)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.stop(cx)))
                .into_any_element()
        });
        let tools = matches!(self.phase, Phase::Live(_)).then(|| {
            [
                export_button(ID, p)
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.export(cx)))
                    .into_any_element(),
                inspector_button(ID, p, self.review_open)
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_review(cx)))
                    .into_any_element(),
            ]
        });
        let actions = stop.into_iter().chain(tools.into_iter().flatten());
        top_bar(ID, p, &bar, actions, cx.reduce_motion())
    }
}

impl SessionView {
    /// Where the session works. A session that started keeps the place it started in; before
    /// that, the composer's tray shows where the next one would run.
    pub(super) fn place(&self) -> (Place, Option<&Path>) {
        match &self.phase {
            Phase::Launching { place, .. } | Phase::Resuming { place, .. } => (place.clone(), None),
            Phase::Live(live) => (live.place.clone(), live.worktree.as_deref()),
            Phase::Empty | Phase::LaunchFailed { .. } => (Place::of(&self.settings), None),
        }
    }
}
