//! The rule as a table, then a replay of the approval fixture against a model of the
//! scroll area. Heights in the replay are rough; what matters is where new output lands
//! relative to the view.

use super::super::anchor::{Row, held_offset};
use super::{AT_END, Event, HOLD_CHARS, Mode, clip, from_end, held_after, reading, scrolled};
use crate::panels::SHOWN_CHARS;
use ch_core::{ClientAction, Session};
use ch_protocol::runner::route_runner_line;

const FIXTURE: &str = include_str!("../../../../../testdata/omp/approval-session.jsonl");
const VIEWPORT: f32 = 100.0;
const EARLIER: f32 = 400.0;
const LINE: f32 = 20.0;
const CHARS_PER_LINE: usize = 8;
const TOOL_CARD: f32 = 160.0;
const TOOL_DONE: usize = 7;

#[test]
fn the_follow_rule() {
    let rows = [
        (Mode::Following, Event::ScrolledUp(1.0), Mode::Reading),
        (Mode::Following, Event::ScrolledUp(0.0), Mode::Following),
        (Mode::Following, Event::ScrolledDown(0.0), Mode::Following),
        (Mode::Following, Event::Latest, Mode::Following),
        (Mode::Reading, Event::ScrolledUp(500.0), Mode::Reading),
        (Mode::Reading, Event::ScrolledUp(AT_END), Mode::Reading),
        (
            Mode::Reading,
            Event::ScrolledDown(AT_END + 1.0),
            Mode::Reading,
        ),
        (Mode::Reading, Event::ScrolledDown(AT_END), Mode::Following),
        (Mode::Reading, Event::ScrolledDown(0.0), Mode::Following),
        (Mode::Reading, Event::Latest, Mode::Following),
    ];
    for (from, event, to) in rows {
        assert_eq!(from.next(event), to, "{from:?} on {event:?}");
    }
}

#[test]
fn one_scroll_up_offers_the_way_back_with_nothing_new_below() {
    let mode = Mode::Following.next(Event::ScrolledUp(1.0));
    assert!(reading(true, mode));
    assert!(!reading(true, Mode::Following));
    assert!(
        !reading(false, Mode::Reading),
        "a session that is not live has nothing to keep up with"
    );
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
/// it at the next layout, a following view is put back at the end on every frame, and a
/// reading view is held by the anchor. The session is live throughout.
struct View {
    top: f32,
    mode: Mode,
    /// The layout of the last frame, which the anchor measures from.
    shown: Layout,
}

impl View {
    fn at(top: f32, mode: Mode, shown: Layout) -> Self {
        View { top, mode, shown }
    }

    fn frame(&mut self, layout: Layout) {
        self.top = if self.mode == Mode::Following {
            layout.max_top()
        } else {
            self.top.clamp(0.0, layout.max_top())
        };
        self.shown = layout;
    }

    /// More output arrived. While reading, the anchor moves the offset before the scroll area
    /// clamps it, as `Anchored` does in prepaint. Leaving the end and coming back are the
    /// reader's to do.
    fn output(&mut self, layout: Layout) {
        if reading(true, self.mode) {
            self.top = -held_offset(-self.top, &rows(self.shown), &rows(layout));
        }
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
    let mut view = View::at(start().max_top(), Mode::Following, start());
    for layout in replay() {
        view.output(layout);
        assert!(view.sees_end(layout));
    }
}

/// The reader stops above the reply, so everything the replay adds lands below them, where
/// the anchor has nothing to hold against and the view must not move at all.
#[test]
fn scrolling_up_keeps_the_view_still_and_offers_the_way_back() {
    let layouts = replay();
    let mut view = View::at(start().max_top(), Mode::Following, start());
    view.output(layouts[0]);
    view.scroll(3.0 * LINE, layouts[0]);
    let reading_at = view.top;
    assert!(reading_at < EARLIER, "the reader is above the reply");
    assert!(reading(true, view.mode), "Jump to latest is offered");
    for layout in &layouts[1..] {
        view.output(*layout);
        assert_px(view.top, reading_at, "the reader's place");
        assert!(
            reading(true, view.mode),
            "new output leaves Jump to latest offered"
        );
    }
    let last = *layouts.last().expect("a fixture");
    assert!(!view.sees_end(last), "the end has grown out of view");
    view.mode = view.mode.next(Event::Latest);
    view.frame(last);
    assert!(view.sees_end(last));
    assert!(!reading(true, view.mode));
}

#[test]
fn scrolling_back_to_the_end_follows_again() {
    let layouts = replay();
    let mut view = View::at(start().max_top(), Mode::Following, start());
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

/// A resume resets the follow with the event Jump to latest sends, so a view left reading at
/// the top comes back to the end and stays there while the thread loads.
#[test]
fn jump_to_latest_from_the_top_keeps_the_end_in_view() {
    let mut view = View::at(0.0, Mode::Reading, start());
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

#[test]
fn reply_growth_above_the_reader_leaves_them_in_place() {
    let layouts = replay();
    let before = layouts[TOOL_DONE];
    let mut view = View::at(before.tools_at() + LINE, Mode::Reading, before);
    view.frame(before);
    let card_before = before.tools_at() - view.top;
    let after = layouts[TOOL_DONE + 1];
    assert!(after.reply > before.reply);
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
