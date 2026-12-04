//! Turns on omp's `ask` dialog, which omp sends only to a host that asks for it.
//!
//! omp 18.13.1 keeps the dialog off in every new process (rpc.md, `set_ask_dialog`). With it off
//! the ask tool falls back to one `select` per question and an `editor` for typed words, which
//! the question card shows one at a time. An omp too old for the command answers it with a
//! failed response, which the driver ignores, so that fallback stays.

use ch_core::SessionState;
use serde_json::json;

use super::{Driver, OmpState};

const ASK_DIALOG_COMMAND: &str = "set_ask_dialog";

impl Driver {
    /// Sends `set_ask_dialog` when the omp a start brought up says it is ready, so it goes out
    /// before the queued prompt. `before` is the session's state before the line was applied.
    pub(super) fn turn_on_ask_dialog(&mut self, before: SessionState) {
        let ready = before == SessionState::Starting && self.session.state() == SessionState::Idle;
        if !ready || self.closed || self.omp != OmpState::Running {
            return;
        }
        let command = json!({ "id": self.next_id(), "type": ASK_DIALOG_COMMAND, "enabled": true });
        self.send_omp(&command, None);
    }
}
