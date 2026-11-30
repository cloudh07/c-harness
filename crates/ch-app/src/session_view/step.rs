//! One tick of a live session, apart from the window: the driver reads what the runner said, and
//! everything that follows from it catches up. The order matters, so it lives in one place that
//! tests can run against a real driver.

use super::{Live, answers, follow};

/// What one step read, for the screen to act on.
pub(super) struct Step {
    /// What the thread showed before the driver read new frames, and after.
    pub(super) before: follow::Shown,
    pub(super) after: follow::Shown,
    /// Something on screen may have changed.
    pub(super) changed: bool,
    /// A reload after a restore replaced the thread.
    pub(super) replaced: bool,
    /// Problems to show the user, in the order they were found.
    pub(super) problems: Vec<String>,
}

impl Live {
    /// Lets the driver read new frames and brings the rest of the session up to date. What the
    /// thread shows is taken before the read, and a stop the user asked for is seen before the
    /// frame that ends it, which is why this goes through `read_frames` and not a bare pump.
    pub(super) fn step(&mut self, cost_cap_cents: Option<u32>) -> Step {
        let before = follow::Shown::of(&self.driver);
        let (finished, pumped) = self.finished.read_frames(&mut self.driver);
        self.finished = finished;
        let caught_up = self.catch_up();
        let spot = answers::Spot::after(self.driver.reply(), self.driver.run_tool_calls());
        let settled = self
            .answers
            .sync(self.driver.session().withdrawn_approvals(), spot);
        let capped = self
            .driver
            .enforce_cost_cap(cost_cap_cents)
            .map(crate::view_model::cap_stopped);
        let after = follow::Shown::of(&self.driver);
        let problems = [
            self.ledger.sync(self.driver.usage().rows()),
            self.ledger.sync_marks(self.driver.marks()),
            caught_up.problem,
            capped,
        ]
        .into_iter()
        .flatten()
        .collect();
        Step {
            before,
            after,
            changed: pumped || settled || caught_up.changed,
            replaced: caught_up.replaced,
            problems,
        }
    }
}

#[cfg(test)]
mod tests {
    use ch_core::SessionState;
    use serde_json::json;

    use super::*;
    use crate::driver::Driver;
    use crate::driver::tests::Rig;
    use crate::driver::tests::checkpoints::wait_sent;
    use crate::driver::tests::cost::running;
    use crate::ledger::Ledger;
    use crate::link::Link;
    use crate::session_view::finished::{Change, Run};
    use crate::session_view::{marks, trace};
    use crate::settings::Settings;
    use crate::view_model::Place;

    /// A live session around the rig's driver. The rig keeps a driver with nothing on the other
    /// end, and its runner stays open for the test to speak through.
    fn live(rig: &mut Rig) -> Live {
        let idle = Link::new(std::io::sink(), std::io::empty(), None::<std::io::Empty>);
        let driver = std::mem::replace(&mut rig.driver, Driver::new(idle, || 1));
        let answers = answers::Answers::new(driver.session().withdrawn_approvals());
        Live {
            session: "s1".into(),
            driver,
            runner: None,
            version: String::new(),
            place: Place::of(&Settings::default()),
            worktree: None,
            first_prompt: "hello".into(),
            turns: Vec::new(),
            prompt: "hello".into(),
            ledger: Ledger::new(None, "s1"),
            hidden: 0,
            noted_file: None,
            waiting: false,
            stopped: false,
            traces: trace::Traces::default(),
            marks: marks::Marks::default(),
            answers,
            restoring_to: None,
            finished: Run::default(),
        }
    }

    #[test]
    fn reply_text_read_in_a_step_is_new_output() {
        let mut rig = Rig::new();
        running(&mut rig);
        rig.queue(&json!({
            "type":"message_update",
            "assistantMessageEvent":{"type":"text_delta","delta":"Found it."}
        }));
        let mut live = live(&mut rig);

        let step = live.step(None);
        assert_eq!(live.driver.reply(), "Found it.");
        assert!(step.changed);
        assert_ne!(
            step.before, step.after,
            "what the thread showed is taken before the read"
        );
    }

    #[test]
    fn a_stop_ended_within_one_step_is_not_told() {
        let mut rig = Rig::new();
        running(&mut rig);
        let mut live = live(&mut rig);
        live.step(None);
        live.finished = live.finished.after(live.driver.session().state()).0;

        assert!(live.driver.stop());
        let stop = wait_sent(&mut rig, "ch_stop", 1).remove(0);
        rig.queue(&json!({"type":"ch_stopped","id":stop["id"],"exit_code":0}));

        live.step(None);
        let state = live.driver.session().state();
        assert!(!live.driver.stopping(), "the end was read in this step");
        assert_eq!(state, SessionState::NeedsReview);
        assert_eq!(
            live.finished.after(state).1,
            Change::Nothing,
            "the user stopped it"
        );
    }
}
