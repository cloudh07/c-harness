//! The rule as a table, then a replay of the approval fixture against a model of the
//! scroll area, then pumps of a real driver. Heights in the replay are rough; what matters
//! is where new output lands relative to the view.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use super::super::anchor::{Row, held_offset};
use super::{AT_END, Event, HOLD_CHARS, Mode, Shown, clip, from_end, held_after, scrolled};
use crate::driver::{Driver, FIRST_REPLY_MS};
use crate::link::Link;
use crate::panels::SHOWN_CHARS;
use ch_core::{ClientAction, HISTORY_COMMAND, MAX_HISTORY_TURNS, Session, SessionState};
use ch_protocol::runner::route_runner_line;
use serde_json::{Value, json};

const FIXTURE: &str = include_str!("../../../../../testdata/omp/approval-session.jsonl");
const VIEWPORT: f32 = 100.0;
const EARLIER: f32 = 400.0;
const LINE: f32 = 20.0;
const CHARS_PER_LINE: usize = 8;
const TOOL_CARD: f32 = 160.0;
const TOOL_DONE: usize = 7;

const READING: Mode = Mode::Reading { unseen: false };
const BEHIND: Mode = Mode::Reading { unseen: true };

#[test]
fn the_follow_rule() {
    let rows = [
        (Mode::Following, Event::Output, Mode::Following),
        (Mode::Following, Event::ScrolledUp(1.0), READING),
        (Mode::Following, Event::ScrolledUp(0.0), Mode::Following),
        (Mode::Following, Event::ScrolledDown(0.0), Mode::Following),
        (Mode::Following, Event::Latest, Mode::Following),
        (READING, Event::Output, BEHIND),
        (BEHIND, Event::Output, BEHIND),
        (READING, Event::ScrolledUp(500.0), READING),
        (BEHIND, Event::ScrolledUp(AT_END), BEHIND),
        (READING, Event::ScrolledDown(AT_END + 1.0), READING),
        (BEHIND, Event::ScrolledDown(AT_END + 1.0), BEHIND),
        (READING, Event::ScrolledDown(AT_END), Mode::Following),
        (BEHIND, Event::ScrolledDown(0.0), Mode::Following),
        (READING, Event::Latest, Mode::Following),
        (BEHIND, Event::Latest, Mode::Following),
    ];
    for (from, event, to) in rows {
        assert_eq!(from.next(event), to, "{from:?} on {event:?}");
    }
}

#[test]
fn distance_from_the_end() {
    let rows = [
        (0.0, 0.0, 0.0),
        (-300.0, 300.0, 0.0),
        (-320.0, 300.0, 0.0),
        (-200.0, 300.0, 100.0),
        (0.0, 300.0, 300.0),
        (20.0, 300.0, 300.0),
    ];
    for (offset, max, want) in rows {
        assert_px(
            from_end(offset, max),
            want,
            &format!("offset {offset}, max {max}"),
        );
    }
    assert_eq!(scrolled(0.0, -100.0, 300.0), None);
    assert_eq!(scrolled(5.0, -100.0, 300.0), Some(Event::ScrolledUp(200.0)));
    assert_eq!(
        scrolled(-5.0, -100.0, 300.0),
        Some(Event::ScrolledDown(200.0))
    );
}

/// Heights in the order `live_thread` stacks them: earlier turns, the reply, the tool calls.
#[derive(Clone, Copy, Debug)]
struct Layout {
    reply: f32,
    tools: f32,
}

impl Layout {
    fn of(session: &Session) -> Self {
        let lines = session.reply().chars().count().div_ceil(CHARS_PER_LINE);
        Layout {
            reply: px(lines) * LINE,
            tools: px(session.tool_calls().len()) * TOOL_CARD,
        }
    }

    fn total(self) -> f32 {
        EARLIER + self.reply + self.tools
    }

    fn max_top(self) -> f32 {
        (self.total() - VIEWPORT).max(0.0)
    }

    fn tools_at(self) -> f32 {
        EARLIER + self.reply
    }
}

fn px(count: usize) -> f32 {
    f32::from(u16::try_from(count).expect("a small count"))
}

/// Two positions closer than this draw on the same pixel.
const SAME_PX: f32 = 0.01;

/// Positions here are sums and differences of f32 heights, so two that should match can still
/// differ in the last bits once a height stops being a whole number.
#[track_caller]
fn assert_px(got: f32, want: f32, what: &str) {
    assert!(
        (got - want).abs() < SAME_PX,
        "{what}: got {got}, want {want}"
    );
}

/// The layout after each fixture line, with the prompt and the approval sent where the app
/// sends them.
fn replay() -> Vec<Layout> {
    let mut session = Session::new();
    session.apply_action(&ClientAction::StartSent);
    FIXTURE
        .lines()
        .enumerate()
        .map(|(n, line)| {
            match n {
                1 => session.apply_action(&ClientAction::PromptSent),
                5 => session.apply_action(&ClientAction::ApprovalAnswered {
                    id: "ui_1".to_owned(),
                }),
                _ => {}
            }
            session.apply_line(&route_runner_line(line).expect("a routable line"));
            Layout::of(&session)
        })
        .collect()
}

fn start() -> Layout {
    Layout::of(&Session::new())
}

/// The scroll area as `transcript` drives it: GPUI moves the offset on a scroll and clamps
/// it at the next layout, and a following view is put back at the end on every frame.
struct View {
    top: f32,
    mode: Mode,
}

impl View {
    fn at(top: f32, mode: Mode) -> Self {
        View { top, mode }
    }

    fn frame(&mut self, layout: Layout) {
        self.top = if self.mode == Mode::Following {
            layout.max_top()
        } else {
            self.top.clamp(0.0, layout.max_top())
        };
    }

    fn output(&mut self, layout: Layout) {
        self.mode = self.mode.next(Event::Output);
        self.frame(layout);
    }

    fn scroll(&mut self, dy: f32, layout: Layout) {
        self.top -= dy;
        if let Some(event) = scrolled(dy, -self.top, layout.max_top()) {
            self.mode = self.mode.next(event);
        }
        self.frame(layout);
    }

    fn sees_end(&self, layout: Layout) -> bool {
        self.top + VIEWPORT >= layout.total()
    }
}

#[test]
fn following_keeps_new_output_in_view() {
    let mut view = View::at(start().max_top(), Mode::Following);
    for layout in replay() {
        view.output(layout);
        assert!(view.sees_end(layout));
    }
}

#[test]
fn scrolling_up_keeps_the_view_still_and_offers_the_way_back() {
    let layouts = replay();
    let mut view = View::at(start().max_top(), Mode::Following);
    view.output(layouts[0]);
    view.scroll(3.0 * LINE, layouts[0]);
    let reading_at = view.top;
    assert_eq!(view.mode, READING);
    for layout in &layouts[1..] {
        view.output(*layout);
        assert_px(view.top, reading_at, "the reader's place");
    }
    assert_eq!(view.mode, BEHIND);
    let last = *layouts.last().expect("a fixture");
    view.mode = view.mode.next(Event::Latest);
    view.frame(last);
    assert!(view.sees_end(last));
    assert_eq!(view.mode, Mode::Following);
}

#[test]
fn scrolling_back_to_the_end_follows_again() {
    let layouts = replay();
    let mut view = View::at(start().max_top(), Mode::Following);
    view.output(layouts[0]);
    view.scroll(3.0 * LINE, layouts[0]);
    view.output(layouts[1]);
    let near_end = layouts[1].max_top() - view.top - AT_END / 2.0;
    view.scroll(-near_end, layouts[1]);
    assert_eq!(view.mode, Mode::Following);
    for layout in &layouts[2..] {
        view.output(*layout);
        assert!(view.sees_end(*layout));
    }
}

#[test]
fn a_resumed_session_opens_at_its_end() {
    let mut view = View::at(0.0, BEHIND);
    view.mode = view.mode.next(Event::Latest);
    let layouts = replay();
    for layout in &layouts {
        view.output(*layout);
    }
    assert!(view.sees_end(*layouts.last().expect("a fixture")));
}

/// The rows the anchor sees in the replay's layout.
fn rows(layout: Layout) -> Vec<Row> {
    vec![
        Row {
            key: "earlier".into(),
            top: 0.0,
            bottom: EARLIER,
        },
        Row {
            key: "turn-now".into(),
            top: EARLIER,
            bottom: layout.tools_at(),
        },
        Row {
            key: "tools".into(),
            top: layout.tools_at(),
            bottom: layout.total(),
        },
    ]
}

/// The anchor moves the offset before the scroll area clamps it, as `Anchored` does in
/// prepaint.
#[test]
fn reply_growth_above_the_reader_leaves_them_in_place() {
    let layouts = replay();
    let before = layouts[TOOL_DONE];
    let mut view = View::at(before.tools_at() + LINE, READING);
    view.frame(before);
    let card_before = before.tools_at() - view.top;
    let after = layouts[TOOL_DONE + 1];
    assert!(after.reply > before.reply);
    view.top = -held_offset(-view.top, &rows(before), &rows(after));
    view.output(after);
    assert_px(
        after.tools_at() - view.top,
        card_before,
        "the card under the reader",
    );
}

#[test]
fn a_following_view_holds_no_reply_start() {
    let long = "a".repeat(SHOWN_CHARS + 500);
    assert_eq!(held_after(false, Some(500), &long), None);
    assert_eq!(clip(&long, None), (&long[500..], true));
}

#[test]
fn reading_holds_where_the_shown_reply_starts() {
    assert_eq!(held_after(true, None, "short"), Some(0));
    let long = "a".repeat(SHOWN_CHARS + 500);
    let held = held_after(true, None, &long);
    assert_eq!(held, Some(500));
    let longer = "a".repeat(SHOWN_CHARS + 1_500);
    let held = held_after(true, held, &longer);
    assert_eq!(held, Some(500), "the start stays while the reply grows");
    assert_eq!(clip(&longer, held), (&longer[500..], true));
}

#[test]
fn a_held_start_gives_way_once_too_much_follows_it() {
    let huge = "a".repeat(500 + HOLD_CHARS + 1);
    let held = held_after(true, Some(500), &huge);
    assert_eq!(held, Some(huge.len() - SHOWN_CHARS));
    assert_eq!(clip(&huge, Some(500)), clip(&huge, None));
}

#[test]
fn a_held_start_off_a_char_boundary_is_not_used() {
    let reply = "é".repeat(10);
    assert_eq!(clip(&reply, Some(1)), (reply.as_str(), false));
    assert_eq!(clip(&reply, Some(999)), (reply.as_str(), false));
    assert_eq!(held_after(true, Some(1), &reply), Some(0));
}

/// The runner's stdout, written by the test one line at a time.
struct Runner {
    rx: Receiver<Vec<u8>>,
    pending: Vec<u8>,
}

impl Read for Runner {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.pending.is_empty() {
            match self.rx.recv() {
                Ok(bytes) => self.pending = bytes,
                Err(_) => return Ok(0),
            }
        }
        let n = buf.len().min(self.pending.len());
        buf[..n].copy_from_slice(&self.pending[..n]);
        self.pending.drain(..n);
        Ok(n)
    }
}

fn say(runner: &Sender<Vec<u8>>, line: &Value) {
    let mut bytes = line.to_string().into_bytes();
    bytes.push(b'\n');
    runner.send(bytes).expect("the link is reading");
}

/// Pumps until `done` holds, and says whether any pump reported a change.
fn pump_until(driver: &mut Driver, done: impl Fn(&Driver) -> bool) -> bool {
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut pumped = false;
    while Instant::now() < deadline {
        pumped |= driver.pump();
        if done(driver) {
            return pumped;
        }
        thread::sleep(Duration::from_millis(2));
    }
    panic!("timed out pumping the driver");
}

/// A started session waiting for the model's first word.
fn waiting(clock: fn() -> u64) -> (Driver, Sender<Vec<u8>>) {
    let (tx, rx) = mpsc::channel();
    let runner = Runner {
        rx,
        pending: Vec::new(),
    };
    let link = Link::new(std::io::sink(), runner, None::<std::io::Empty>);
    let mut driver = Driver::new(link, clock);
    driver.start("s1", Vec::new(), BTreeMap::new(), "hello".into());
    say(&tx, &json!({"type":"ready"}));
    pump_until(&mut driver, |d| d.session().reply_wait().is_some());
    (driver, tx)
}

#[test]
fn the_late_note_is_not_new_output() {
    static NOW: AtomicU64 = AtomicU64::new(1);
    fn now() -> u64 {
        NOW.load(Ordering::SeqCst)
    }
    let (mut driver, _runner) = waiting(now);
    let before = Shown::of(&driver);
    NOW.fetch_add(FIRST_REPLY_MS, Ordering::SeqCst);
    assert!(driver.pump());
    assert!(driver.first_reply_late());
    let after = Shown::of(&driver);
    assert_eq!(READING.after_pump(before, after), READING);
}

#[test]
fn usage_and_checkpoint_frames_are_not_new_output() {
    let (mut driver, runner) = waiting(|| 1);
    let before = Shown::of(&driver);
    say(
        &runner,
        &json!({"type":"turn_end","turnIndex":0,"toolResults":[],
            "message":{"role":"assistant","provider":"anthropic","model":"m",
            "stopReason":"toolUse","usage":{"input":10,"output":2,"cacheRead":0,
            "cacheWrite":0,"totalTokens":12,"cost":{"total":0.001}}}}),
    );
    say(
        &runner,
        &json!({"type":"ch_checkpoints","checkpoints":[
            {"turn":1,"commit":"abc123","kind":"run","at":1}]}),
    );
    let pumped = pump_until(&mut driver, |d| {
        !d.usage().rows().is_empty() && d.session().checkpoints_on()
    });
    assert!(pumped);
    let after = Shown::of(&driver);
    assert_eq!(READING.after_pump(before, after), READING);
}

#[test]
fn an_approval_request_is_not_new_output() {
    let (mut driver, runner) = waiting(|| 1);
    say(&runner, &json!({"type":"agent_start"}));
    pump_until(&mut driver, |d| {
        d.session().state() == SessionState::Running
    });
    let before = Shown::of(&driver);
    say(
        &runner,
        &json!({"type":"extension_ui_request","id":"ui_1","method":"select",
            "title":"Allow tool: bash\nArguments:\n  command: cargo test",
            "options":["Approve","Deny"]}),
    );
    pump_until(&mut driver, |d| {
        d.session().state() == SessionState::NeedsYou
    });
    let after = Shown::of(&driver);
    assert_eq!(READING.after_pump(before, after), READING);
}

#[test]
fn reply_text_is_new_output() {
    let (mut driver, runner) = waiting(|| 1);
    let before = Shown::of(&driver);
    say(
        &runner,
        &json!({"type":"message_update",
            "assistantMessageEvent":{"type":"text_delta","delta":"Found it."}}),
    );
    pump_until(&mut driver, |d| !d.session().reply().is_empty());
    let after = Shown::of(&driver);
    assert_eq!(READING.after_pump(before, after), BEHIND);
    assert_eq!(Mode::Following.after_pump(before, after), Mode::Following);
}

#[test]
fn the_disconnected_banner_is_new_output() {
    let (mut driver, runner) = waiting(|| 1);
    let before = Shown::of(&driver);
    drop(runner);
    pump_until(&mut driver, Driver::closed);
    let after = Shown::of(&driver);
    assert_eq!(READING.after_pump(before, after), BEHIND);
}

/// What the driver writes to the runner.
#[derive(Clone, Default)]
struct Sent(Arc<Mutex<Vec<u8>>>);

impl Write for Sent {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().expect("not poisoned").extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Sent {
    fn page_request(&self) -> Option<String> {
        let bytes = self.0.lock().expect("not poisoned").clone();
        String::from_utf8_lossy(&bytes)
            .lines()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .find(|frame| frame["type"] == HISTORY_COMMAND)
            .and_then(|frame| frame["id"].as_str().map(str::to_owned))
    }
}

#[test]
fn earlier_turns_and_the_note_on_hidden_ones_are_not_new_output() {
    let (tx, rx) = mpsc::channel();
    let sent = Sent::default();
    let runner = Runner {
        rx,
        pending: Vec::new(),
    };
    let link = Link::new(sent.clone(), runner, None::<std::io::Empty>);
    let mut driver = Driver::new(link, || 1);
    assert!(driver.resume("s1", Vec::new(), BTreeMap::new(), Vec::new()));
    say(&tx, &json!({"type":"ready"}));
    pump_until(&mut driver, |_| sent.page_request().is_some());
    let before = Shown::of(&driver);
    let prompts: Vec<Value> = (0..=MAX_HISTORY_TURNS)
        .map(|n| json!({"role":"user","content":format!("Turn {n}")}))
        .collect();
    say(
        &tx,
        &json!({"id":sent.page_request(),"type":"response","command":HISTORY_COMMAND,
            "success":true,"data":{"messages":prompts}}),
    );
    pump_until(&mut driver, |d| !d.loading_history());
    let earlier = driver.take_history().expect("the earlier conversation");
    assert_eq!(earlier.hidden, 1, "the note on hidden turns shows");
    let after = Shown::of(&driver);
    assert_eq!(READING.after_pump(before, after), READING);
}
