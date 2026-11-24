//! The loading ring in each size and each place it is used, in both themes side by side, so it
//! can be looked at without driving a session. Opened with `--gallery`.
//!
//! With `--frame-trace=<path>` the window shows a test bench instead, [`lab`]: one ring drawn
//! four ways, to find out why it reads as stutter. Nothing else is drawn then, so the rest of the
//! gallery adds no cost to a frame. The bench records how evenly one of its rings was laid out and
//! writes that to the path as it runs and when the window closes. See [`trace`].

mod lab;
mod trace;

use std::path::PathBuf;

use ch_ui::ring::{LG, MD, SM};
use ch_ui::{DARK, LIGHT, Palette};
use gpui_kit::{
    App, AppContext, Context, Div, InteractiveElement, IntoElement, ParentElement, Render, Result,
    Stateful, Styled, TitlebarOptions, Window, WindowBounds, WindowOptions, div, px, rgb, size,
};

use crate::assets::Icon;
use crate::ring::{in_flight, ring, still};
use crate::widgets::{Tone, busy_button, button, eyebrow, icon_text_button};
use trace::Recorder;

/// The argument that opens the gallery instead of the app.
pub const FLAG: &str = "--gallery";
/// Beside [`FLAG`], shows every ring as it stands when the system asks for less motion.
const REDUCE_MOTION_FLAG: &str = "--reduce-motion";

const WIDTH: f32 = 1366.0;
const HEIGHT: f32 = 768.0;
/// As wide as the review panel, where a line that names work in flight wraps.
const NARROW: f32 = 288.0;

/// Opens the gallery window. The caller skips the app's own window.
pub fn open(cx: &mut App) -> Result<()> {
    if std::env::args().any(|arg| arg == REDUCE_MOTION_FLAG) {
        cx.set_reduce_motion(true);
    }
    let trace = trace::target(std::env::args()).map(|path| record(path, cx));
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::centered(size(px(WIDTH), px(HEIGHT)), cx)),
        titlebar: Some(TitlebarOptions {
            title: Some("C-Harness gallery".into()),
            ..Default::default()
        }),
        ..Default::default()
    };
    gpui_kit::open_window(options, cx, move |_, cx| cx.new(|_| Gallery { trace })).map(drop)
}

/// Starts a record that is written to `path` while the bench runs and when the gallery closes.
///
/// A bench stopped from its terminal never gets to close, so the record is also written every
/// [`trace::SAVE_EVERY`] from a thread of its own. Both ways out write it too, the window closing
/// and the app quitting, since either can come first. A later write puts its record over the one
/// before.
fn record(path: PathBuf, cx: &App) -> Recorder {
    let recorder = Recorder::start();
    if let Err(err) = recorder.keep_saving(path.clone(), trace::SAVE_EVERY) {
        eprintln!("c-harness: the frame trace is written only when the gallery closes: {err}");
    }
    let (on_close, on_quit) = (recorder.clone(), recorder.clone());
    let quit_path = path.clone();
    cx.on_window_closed(move |_, _| on_close.save(&path))
        .detach();
    cx.on_app_quit(move |_| {
        on_quit.save(&quit_path);
        async {}
    })
    .detach();
    recorder
}

struct Gallery {
    /// The record the test bench fills. When the command line asked for one, the bench is shown
    /// in place of the gallery.
    trace: Option<Recorder>,
}

impl Render for Gallery {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let page = div().flex().size_full().text_sm();
        match &self.trace {
            Some(trace) => page.child(bench(LIGHT, trace.clone(), trace.drawn())),
            None => page
                .child(column("light", LIGHT))
                .child(column("dark", DARK)),
        }
    }
}

/// One theme's share of the window, with nothing in it yet.
fn side(id: &'static str, p: Palette) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .gap_3()
        .p_6()
        .bg(rgb(p.bg))
        .text_color(rgb(p.text))
}

/// The test bench on its own, drawn for the `draws`th time. It draws fewer moving rings than the
/// gallery does.
fn bench(p: Palette, trace: Recorder, draws: u64) -> Stateful<Div> {
    side("bench", p)
        .child(eyebrow(p, "Compare: one ring, four ways"))
        .child(lab::rows(p, trace, draws))
}

fn column(id: &'static str, p: Palette) -> Stateful<Div> {
    side(id, p)
        .child(eyebrow(p, "Sizes"))
        .child(sizes(p))
        .child(eyebrow(p, "Buttons"))
        .child(buttons(p))
        .child(eyebrow(p, "Lines"))
        .child(lines(p))
        .child(eyebrow(p, "Motion reduced"))
        .child(stills(p))
}

fn pair(mark: impl IntoElement, label: Div) -> Div {
    div().flex().items_center().gap_2().child(mark).child(label)
}

fn sizes(p: Palette) -> Div {
    let muted = rgb(p.text_muted);
    div()
        .flex()
        .items_center()
        .gap_6()
        .child(pair(
            ring("sm", SM, p.text_muted),
            div()
                .text_xs()
                .text_color(muted)
                .child("12, beside extra-small text"),
        ))
        .child(pair(
            ring("md", MD, p.text_muted),
            div().text_color(muted).child("14, beside small text"),
        ))
        .child(pair(
            ring("lg", LG, p.text),
            div().child("16, in the setup rows"),
        ))
}

fn buttons(p: Palette) -> Div {
    div()
        .flex()
        .items_center()
        .gap_3()
        .child(busy_button(p, "landing", "Landing", Tone::Primary))
        .child(icon_text_button(
            p,
            "land",
            Icon::GitPullRequest,
            "Land and open PR",
            Tone::Primary,
            true,
        ))
        .child(busy_button(p, "discarding", "Discarding", Tone::Plain))
        .child(button(p, "discard", "Discard", Tone::Plain, false))
}

fn lines(p: Palette) -> Div {
    let narrow = |text: &'static str| div().w(px(NARROW)).child(in_flight(p, SM, text).text_xs());
    div()
        .flex()
        .flex_col()
        .gap_3()
        .child(in_flight(p, MD, "Starting the agent"))
        .child(narrow("Stopping the agent."))
        .child(narrow(
            "Restoring. The tree it replaces is saved first, so this can be undone.",
        ))
}

fn stills(p: Palette) -> Div {
    div()
        .flex()
        .items_center()
        .gap_6()
        .child(still(SM, p.text_muted))
        .child(still(MD, p.text_muted))
        .child(pair(
            still(LG, p.text),
            div().child("The first frame, held."),
        ))
}
