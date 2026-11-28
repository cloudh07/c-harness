//! The loading ring in each size and each place it is used, in both themes side by side, so it
//! can be looked at without driving a session. Opened with `--gallery`.
//!
//! With `--frame-trace=<path>` the window shows a test bench instead, [`lab`]: one ring drawn
//! four ways, to find out why it reads as stutter. Nothing else is drawn then, so the rest of the
//! gallery adds no cost to a frame. The bench records how evenly one of its rings was laid out and
//! writes that to the path as it runs and when the window closes. See [`trace`].
//!
//! With `--gallery-page=buttons` it shows the button page instead, [`buttons`]: every tone in
//! every state, the sizes, and the Copy button's done face, held and live. With
//! `--gallery-page=cells` it shows the nine-cell mark, [`cells`]: the board's alphabet of states,
//! every state in every size, the stills shown when motion is reduced, and the rows of cells for
//! the context meter, a risk level and a trace's steps.
//!
//! With `--gallery-page=states` it shows the state matrix, [`states`]: each control held in
//! every state, a status chip for each session state, the board's open choice for a landed chip,
//! and a segmented control and the prompt chips, which can be used.
//!
//! With `--gallery-page=parts` it shows the small parts, [`parts`]: skeleton, key caps, chips,
//! meters, callouts, the chip for what waits for the core, the board's icons and the small mark.
//! With `--gallery-page=colors` it shows the colour system, [`colors`]: the neutral ramp, the
//! three hues, where each role may and may not appear, and the session states in one line.
//! With `--gallery-page=rows` it shows the session row, [`rows`]: the board's row in every
//! session state and every look, a list that can be clicked to watch the selection glide, and
//! the states folded into the sidebar's rail.
//! With `--gallery-page=lines` it shows the thread's lines, [`thread_lines`]: the checkpoint
//! marker in each of its states and the tool row running, through, failed and open. With
//! `--gallery-page=activity` it shows the activity line in each state the board draws and the
//! card a new session opens on, [`activity`]. With `--gallery-page=traces` it shows a turn's
//! steps under their header, folded and open, with the tape of cells, [`traces`]. With
//! `--gallery-page=reply` it shows the prompt bubble and the reply as it arrives, finishes, stops
//! and fails, with its code blocks, [`reply`]. With `--gallery-page=approval` it shows the
//! approval card at low and high risk and when only Deny is offered, the board's proposal, and
//! the lines a card leaves once answered, [`approval`]. With `--gallery-page=composer` it shows
//! the prompt box empty, focused with a draft, during a run, while a request waits and once the
//! session has landed, [`composer`]. With `--gallery-page=top-bar` it shows the top bar in each
//! state a session goes through, from not started to disconnected, [`top_bar`]. With
//! `--gallery-page=inspector` it shows the inspector with its tabs over the Changes tab, the
//! board's change read into file cards and a cut patch, [`inspector`].

mod activity;
mod approval;
mod buttons;
mod cells;
mod colors;
mod composer;
mod inspector;
mod lab;
mod parts;
mod reply;
mod rows;
mod states;
mod thread_lines;
mod top_bar;
mod trace;
mod traces;

use std::path::PathBuf;

use ch_ui::ring::{LG, MD, SM};
use ch_ui::{DARK, LIGHT, Palette, tokens};
use gpui_kit::{
    AnyView, App, AppContext, Context, Div, Entity, InteractiveElement, IntoElement, ParentElement,
    Render, Result, SharedString, Stateful, StatefulInteractiveElement, Styled, TitlebarOptions,
    Window, WindowBounds, WindowOptions, div, px, rgb, size,
};

use crate::assets::Icon;
use crate::copy::CopyButton;
use crate::parts::core_chip;
use crate::ring::{in_flight, ring, still};
use crate::seg::Segmented;
use crate::widgets::{Face, Run, Tone, busy_button, eyebrow};
use trace::Recorder;

/// The argument that opens the gallery instead of the app.
pub const FLAG: &str = "--gallery";
/// Beside [`FLAG`], shows every ring as it stands when the system asks for less motion.
const REDUCE_MOTION_FLAG: &str = "--reduce-motion";
/// Beside [`FLAG`], picks the page: `rings`, the default, `buttons`, `cells`, `states`, `parts`,
/// `colors`, `rows`, `lines`, `activity`, `traces`, `reply`, `approval`, `composer`, `top-bar`
/// or `inspector`.
const PAGE_PREFIX: &str = "--gallery-page=";
/// What the live Copy button on the button page puts on the clipboard.
const COPY_SAMPLE: &str = "cargo test -p ch-session restore";

const WIDTH: f32 = 1366.0;
const HEIGHT: f32 = 768.0;
/// As wide as the review panel, where a line that names work in flight wraps.
const NARROW: f32 = 288.0;
/// The board's spacing for figures: across and down between figures, between a figure and its
/// caption, and between the parts of an inline figure.
const SPECS_GAP_X: f32 = 24.0;
const SPECS_GAP_Y: f32 = 20.0;
const CAPTION_GAP: f32 = 8.0;
const INLINE_GAP: f32 = 8.0;

/// What the gallery window shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Rings,
    Buttons,
    Cells,
    States,
    Parts,
    Colors,
    Rows,
    Lines,
    Activity,
    Traces,
    Reply,
    Approval,
    Composer,
    TopBar,
    Inspector,
}

impl Page {
    /// Reads [`PAGE_PREFIX`] from the command line. No page named means the rings; a name the
    /// gallery does not know is an error, so a typo is not mistaken for the default page.
    fn from_args(args: impl IntoIterator<Item = String>) -> std::result::Result<Self, String> {
        let Some(name) = args
            .into_iter()
            .find_map(|arg| arg.strip_prefix(PAGE_PREFIX).map(str::to_owned))
        else {
            return Ok(Page::Rings);
        };
        match name.as_str() {
            "rings" => Ok(Page::Rings),
            "buttons" => Ok(Page::Buttons),
            "cells" => Ok(Page::Cells),
            "states" => Ok(Page::States),
            "parts" => Ok(Page::Parts),
            "colors" => Ok(Page::Colors),
            "rows" => Ok(Page::Rows),
            "lines" => Ok(Page::Lines),
            "activity" => Ok(Page::Activity),
            "traces" => Ok(Page::Traces),
            "reply" => Ok(Page::Reply),
            "approval" => Ok(Page::Approval),
            "composer" => Ok(Page::Composer),
            "top-bar" => Ok(Page::TopBar),
            "inspector" => Ok(Page::Inspector),
            other => Err(format!(
                "no gallery page is called \"{other}\"; the pages are rings, buttons, cells, \
                 states, parts, colors, rows, lines, activity, traces, reply, approval, \
                 composer, top-bar and inspector"
            )),
        }
    }
}

/// Opens the gallery window. The caller skips the app's own window.
pub fn open(cx: &mut App) -> Result<()> {
    let page = Page::from_args(std::env::args()).map_err(std::io::Error::other)?;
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
    gpui_kit::open_window(options, cx, move |_, cx| {
        cx.new(|cx| {
            let live = [LIGHT, DARK].map(|p| {
                cx.new(|cx| Segmented::new("seg-live", "View", crate::inspector::TAB_LABELS, p, cx))
            });
            let copy = [LIGHT, DARK].map(|p| {
                cx.new(|_| {
                    CopyButton::new(
                        "copy-live",
                        p,
                        COPY_SAMPLE,
                        Tone::Plain,
                        tokens::button::MEDIUM,
                    )
                })
            });
            let morph = [LIGHT, DARK].map(|p| cx.new(|cx| cells::StateMorph::new(p, cx)));
            let rows = [LIGHT, DARK].map(|p| cx.new(|_| rows::LiveList::new(p)));
            Gallery {
                trace,
                page,
                live,
                copy,
                morph,
                rows,
            }
        })
    })
    .map(drop)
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
    page: Page,
    /// A segmented control in each theme, light then dark, that can be used on the state page.
    live: [Entity<Segmented>; 2],
    /// A Copy button in each theme, light then dark, that can be pressed on the button page.
    copy: [Entity<CopyButton>; 2],
    /// The state morph specimen in each theme, light then dark, for the cells page. Its clock
    /// only redraws it, so it costs a window that does not show it nothing but a timer.
    morph: [Entity<cells::StateMorph>; 2],
    /// A list of session rows in each theme, light then dark, that can be clicked on the row
    /// page.
    rows: [Entity<rows::LiveList>; 2],
}

impl Render for Gallery {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let window = div().flex().size_full().text_sm();
        match (&self.trace, self.page) {
            (Some(trace), _) => window.child(bench(LIGHT, trace.clone(), trace.drawn())),
            (None, Page::Rings) => window
                .child(column("light", LIGHT))
                .child(column("dark", DARK)),
            (None, Page::Buttons) => {
                let [light, dark] = self.copy.clone().map(AnyView::from);
                window
                    .child(buttons::column("light", LIGHT, light))
                    .child(buttons::column("dark", DARK, dark))
            }
            (None, Page::Parts) => window
                .child(parts::column("light", LIGHT))
                .child(parts::column("dark", DARK)),
            (None, Page::Colors) => {
                let reduce_motion = cx.reduce_motion();
                window
                    .child(colors::column("light", LIGHT, reduce_motion))
                    .child(colors::column("dark", DARK, reduce_motion))
            }
            (None, Page::Cells) => {
                let reduce_motion = cx.reduce_motion();
                let [light, dark] = self.morph.clone().map(AnyView::from);
                window
                    .child(cells::column("light", LIGHT, light, reduce_motion))
                    .child(cells::column("dark", DARK, dark, reduce_motion))
            }
            (None, Page::States) => {
                let reduce_motion = cx.reduce_motion();
                let [light, dark] = self.live.clone().map(AnyView::from);
                window
                    .child(states::column("light", LIGHT, light, reduce_motion))
                    .child(states::column("dark", DARK, dark, reduce_motion))
            }
            (None, Page::Rows) => {
                let reduce_motion = cx.reduce_motion();
                let [light, dark] = self.rows.clone().map(AnyView::from);
                window
                    .child(rows::column("light", LIGHT, light, reduce_motion))
                    .child(rows::column("dark", DARK, dark, reduce_motion))
            }
            (None, Page::Lines) => {
                let reduce_motion = cx.reduce_motion();
                window
                    .child(thread_lines::column("light", LIGHT, reduce_motion))
                    .child(thread_lines::column("dark", DARK, reduce_motion))
            }
            (None, Page::Activity) => {
                let reduce_motion = cx.reduce_motion();
                window
                    .child(activity::column("light", LIGHT, reduce_motion))
                    .child(activity::column("dark", DARK, reduce_motion))
            }
            (None, Page::Traces) => {
                let reduce_motion = cx.reduce_motion();
                window
                    .child(traces::column("light", LIGHT, reduce_motion))
                    .child(traces::column("dark", DARK, reduce_motion))
            }
            (None, Page::Reply) => {
                let reduce_motion = cx.reduce_motion();
                window
                    .child(reply::column("light", LIGHT, reduce_motion))
                    .child(reply::column("dark", DARK, reduce_motion))
            }
            (None, Page::Approval) => window
                .child(approval::column("light", LIGHT))
                .child(approval::column("dark", DARK)),
            (None, Page::Composer) => window
                .child(composer::column("light", LIGHT))
                .child(composer::column("dark", DARK)),
            (None, Page::TopBar) => {
                let reduce_motion = cx.reduce_motion();
                window
                    .child(top_bar::column("light", LIGHT, reduce_motion))
                    .child(top_bar::column("dark", DARK, reduce_motion))
            }
            (None, Page::Inspector) => window
                .child(inspector::column("light", LIGHT))
                .child(inspector::column("dark", DARK)),
        }
    }
}

/// A small faint name over or beside a specimen.
fn caption(p: Palette, text: impl Into<SharedString>) -> Div {
    let style = tokens::text::CAPTION;
    div()
        .text_size(px(style.size))
        .line_height(px(style.line))
        .text_color(rgb(p.text_faint))
        .child(text.into())
}

/// A column `width` px wide holding one specimen, so specimens line up.
fn cell(width: f32, child: impl IntoElement) -> Div {
    div().w(px(width)).flex().items_center().child(child)
}

/// `body` with a small faint caption under it, as the board's figures have.
fn figure(p: Palette, body: impl IntoElement, text: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .flex_col()
        .items_start()
        .gap(px(CAPTION_GAP))
        .child(body)
        .child(caption(p, text))
}

/// A figure whose caption ends with the chip for what waits for the core, as the board marks a
/// specimen the session model cannot give the words for yet.
fn core_figure(p: Palette, body: impl IntoElement, text: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .flex_col()
        .items_start()
        .gap(px(CAPTION_GAP))
        .child(body)
        .child(inline().child(caption(p, text)).child(core_chip(p)))
}

/// Figures side by side, wrapping onto new lines, as the board's rows of specimens are.
fn specs() -> Div {
    div()
        .flex()
        .flex_wrap()
        .items_start()
        .gap_x(px(SPECS_GAP_X))
        .gap_y(px(SPECS_GAP_Y))
}

/// A row that wraps, its parts centred on one line, as the board's inline figures are.
fn inline() -> Div {
    div().flex().flex_wrap().items_center().gap(px(INLINE_GAP))
}

/// One theme's share of the window, with nothing in it yet.
fn side(id: &'static str, p: Palette) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .overflow_y_scroll()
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

/// Each button in flight beside itself at rest, so the two widths can be compared.
fn buttons(p: Palette) -> Div {
    let land = Face::icon(Icon::GitPullRequest, "Land and open PR");
    let discard = Face::text("Discard for good");
    div()
        .flex()
        .items_center()
        .gap_3()
        .child(busy_button(
            p,
            "landing",
            &land,
            "Landing",
            Tone::Primary,
            Run::InFlight,
        ))
        .child(busy_button(
            p,
            "land",
            &land,
            "Landing",
            Tone::Primary,
            Run::Ready,
        ))
        .child(busy_button(
            p,
            "discarding",
            &discard,
            "Discarding",
            Tone::Danger,
            Run::InFlight,
        ))
        .child(busy_button(
            p,
            "discard",
            &discard,
            "Discarding",
            Tone::Danger,
            Run::Ready,
        ))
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

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|arg| (*arg).to_owned()).collect()
    }

    #[test]
    fn the_rings_show_when_no_page_is_named() {
        assert_eq!(Page::from_args(args(&["c-harness", FLAG])), Ok(Page::Rings));
    }

    #[test]
    fn a_page_is_picked_by_its_name() {
        assert_eq!(
            Page::from_args(args(&["c-harness", FLAG, "--gallery-page=buttons"])),
            Ok(Page::Buttons)
        );
        assert_eq!(
            Page::from_args(args(&["--gallery-page=rings"])),
            Ok(Page::Rings)
        );
        assert_eq!(
            Page::from_args(args(&["c-harness", FLAG, "--gallery-page=cells"])),
            Ok(Page::Cells)
        );
        assert_eq!(
            Page::from_args(args(&["--gallery-page=states"])),
            Ok(Page::States)
        );
        assert_eq!(
            Page::from_args(args(&["c-harness", FLAG, "--gallery-page=parts"])),
            Ok(Page::Parts)
        );
        assert_eq!(
            Page::from_args(args(&["--gallery-page=colors"])),
            Ok(Page::Colors)
        );
        assert_eq!(
            Page::from_args(args(&["c-harness", FLAG, "--gallery-page=rows"])),
            Ok(Page::Rows)
        );
        assert_eq!(
            Page::from_args(args(&["--gallery-page=lines"])),
            Ok(Page::Lines)
        );
        assert_eq!(
            Page::from_args(args(&["c-harness", FLAG, "--gallery-page=activity"])),
            Ok(Page::Activity)
        );
        assert_eq!(
            Page::from_args(args(&["--gallery-page=traces"])),
            Ok(Page::Traces)
        );
        assert_eq!(
            Page::from_args(args(&["c-harness", FLAG, "--gallery-page=reply"])),
            Ok(Page::Reply)
        );
        assert_eq!(
            Page::from_args(args(&["--gallery-page=approval"])),
            Ok(Page::Approval)
        );
        assert_eq!(
            Page::from_args(args(&["--gallery-page=composer"])),
            Ok(Page::Composer)
        );
        assert_eq!(
            Page::from_args(args(&["--gallery-page=top-bar"])),
            Ok(Page::TopBar)
        );
        assert_eq!(
            Page::from_args(args(&["--gallery-page=inspector"])),
            Ok(Page::Inspector)
        );
    }

    #[test]
    fn an_unknown_page_is_an_error_that_names_the_pages() {
        let err = Page::from_args(args(&["--gallery-page=button"])).unwrap_err();
        assert!(err.contains("\"button\""), "{err}");
        assert!(
            err.contains(
                "rings, buttons, cells, states, parts, colors, rows, lines, activity, traces, \
                 reply, approval, composer, top-bar and inspector"
            ),
            "{err}"
        );
    }
}
