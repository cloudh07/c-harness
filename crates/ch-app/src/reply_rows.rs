//! The prompt and the reply in the thread. The prompt sits in a bubble on the right. The reply is
//! cut into prose, drawn as Markdown, and fenced code blocks, each under a header that names its
//! language and holds Copy; how the reply ended reads on the line under it.
//!
//! Text is appended as it arrives and never re-flows what is on screen: a code block is a block
//! from its first line, and its Copy waits for the closing fence. What arrived stays when a reply
//! stops or fails. Code is plain until a highlighter exists.

use ch_ui::cells::State;
use ch_ui::thread::{bubble, code_block, line, reply};
use ch_ui::{DARK, Palette, tokens};
use gpui_kit::base::{SelectableText, TextView, TextViewStyle};
use gpui_kit::{
    App, ClickEvent, Div, ElementId, HighlightStyle, Hsla, ImageSource, InteractiveElement,
    ParentElement, Resource, SharedString, SharedUri, StatefulInteractiveElement, StyleRefinement,
    Styled, Window, div, px, rems, rgb,
};

use crate::assets::Icon;
use crate::copy::CopyButton;
use crate::thread_rows::{Elapsed, activity, row_line, settled, typed};
use crate::trace_rows::part;
use crate::view_model::{Block, Code, Now, Tail, blocks, tail};
use crate::widgets::{Callout, MONO, SELECTION_ALPHA, Tone, callout, hsla};

/// The group a finished reply's Copy takes its hover from.
const REPLY_GROUP: &str = "ch-reply";
/// Pixels in a rem: the window's root font size, which the text view's gaps count in.
const REM: f32 = 16.0;
/// The most of one reply the thread draws. A longer reply shows its end, in whole blocks.
pub(crate) const SHOWN_CHARS: usize = 20_000;
/// Over a reply cut to its end.
pub const CLIPPED: &str = "Only the end of this reply is shown.";
/// The line under a reply the person stopped.
pub const STOPPED: &str = "Stopped by you. The text above is what arrived.";
/// The callout under a reply the agent never finished. The session is over once the agent
/// exits, so the way on is a new one.
pub const FAILED: &str = "The agent exited while the reply was arriving, so the text above is \
                          incomplete. Start a new session to try again.";

/// How a reply ended, or that it has not yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum End {
    /// Still arriving: the activity line follows, and no cursor glyph sits in the text.
    Going(Doing),
    /// Finished: Copy for the whole reply shows on hover or focus. `held` keeps it in view, for
    /// the gallery.
    Complete { held: bool },
    /// The person stopped it; the partial text is kept.
    Stopped,
    /// The agent exited mid-reply: what happened, what is kept, what to do.
    Failed,
}

/// The activity line under a turn in flight.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Doing {
    pub state: State,
    pub words: SharedString,
    pub elapsed: Option<Elapsed>,
}

impl Doing {
    /// The line `now` describes. When it is worth timing, its clock is keyed by `clock` from
    /// what it times, so the count starts again when that changes.
    pub fn new(now: Now, clock: impl FnOnce(&str) -> ElementId) -> Self {
        Self {
            state: now.state,
            elapsed: now
                .since
                .as_deref()
                .map(|since| Elapsed::Since(clock(since))),
            words: now.words.into(),
        }
    }
}

/// The person's prompt: selectable text in a surface bubble on the right.
pub fn prompt_bubble(id: impl Into<ElementId>, p: Palette, text: impl Into<SharedString>) -> Div {
    typed(div(), bubble::TEXT)
        .self_end()
        .max_w(px(bubble::MAX_WIDTH))
        .px(px(bubble::PAD_X))
        .py(px(bubble::PAD_Y))
        .rounded(px(bubble::RADIUS))
        .bg(rgb(p.surface))
        .text_color(rgb(p.text))
        .child(SelectableText::new(id, text.into()))
}

/// What sits right above the line under a reply.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Above {
    /// Nothing arrived: the line stands alone.
    Nothing,
    /// Lines of text: prose, or a trace's rows.
    Text,
    /// A box: a code block.
    Box,
}

/// What a reply whose last block is `last` ends on.
fn above(last: Option<&Block>) -> Above {
    match last {
        None => Above::Nothing,
        Some(Block::Prose(_)) => Above::Text,
        Some(Block::Code(_)) => Above::Box,
    }
}

/// The agent's reply, cut into its blocks, then the line that says how it ended. A reply longer
/// than the thread draws shows its last blocks under a note that says so.
pub fn reply_view(
    id: impl Into<ElementId>,
    p: Palette,
    text: &str,
    end: End,
    reduce_motion: bool,
) -> Div {
    let id = id.into();
    let (body, last) = reply_body(&id, p, text, matches!(end, End::Going(_)), SHOWN_CHARS);
    reply_column()
        .child(body)
        .child(reply_end(&id, p, text, end, last, reduce_motion))
}

/// The column a reply's pieces and its last line stack in. Copy under a finished reply takes
/// its hover from the whole column.
pub(crate) fn reply_column() -> Div {
    div().group(REPLY_GROUP).flex().flex_col()
}

/// One stretch of a reply cut into its blocks, and what it ends on. `going` leaves a code block
/// without its closing fence open, for a stretch still arriving. A stretch longer than `room`
/// characters shows its last blocks under a note that says so.
pub(crate) fn reply_body(
    id: &ElementId,
    p: Palette,
    text: &str,
    going: bool,
    room: usize,
) -> (Div, Above) {
    let Tail {
        first,
        blocks: cut,
        clipped,
    } = tail(blocks(text, going), room);
    let last = above(cut.last());
    let body = (first..).zip(cut).fold(
        div().flex().flex_col().gap(px(reply::BLOCK_GAP)),
        |body, (i, block)| {
            let block_id = part(id, format!("block {i}"));
            body.child(match block {
                Block::Prose(text) => prose(block_id, p, text),
                Block::Code(code) => code_view(&block_id, p, code),
            })
        },
    );
    let column = div()
        .flex()
        .flex_col()
        .children(clipped.then(|| row_line(p).min_h(px(line::HEIGHT)).child(CLIPPED)))
        .child(body);
    (column, last)
}

/// The line under a reply that says how it ended, spaced from what sits above it. `text` is
/// the whole reply, for Copy.
pub(crate) fn reply_end(
    id: &ElementId,
    p: Palette,
    text: &str,
    end: End,
    above: Above,
    reduce_motion: bool,
) -> Div {
    let gap = end_gap(above, &end);
    ending(id, p, text, end, reduce_motion).mt(px(gap))
}

/// The space between what a reply ends on and the line under it. A code block and the failure
/// callout are boxes and keep the block gap; a finished reply's Copy sits close under its text;
/// the activity and Stopped lines follow the text with none, their own height spacing them.
fn end_gap(above: Above, end: &End) -> f32 {
    match (above, end) {
        (Above::Nothing, _) | (Above::Text, End::Going(_) | End::Stopped) => 0.0,
        (_, End::Failed) | (Above::Box, _) => reply::BLOCK_GAP,
        (Above::Text, End::Complete { .. }) => reply::FOOT_TOP,
    }
}

/// The line under a reply that says how it ended.
fn ending(id: &ElementId, p: Palette, text: &str, end: End, reduce_motion: bool) -> Div {
    match end {
        End::Going(Doing {
            state,
            words,
            elapsed,
        }) => activity(
            part(id, "activity"),
            p,
            state,
            words,
            elapsed,
            reduce_motion,
        ),
        End::Complete { held } => {
            let copy = copy_text(p, part(id, "copy"), text.to_owned());
            div().flex().px(px(reply::PAD_X)).child(if held {
                copy
            } else {
                copy.shown_on_hover(REPLY_GROUP)
            })
        }
        End::Stopped => settled(p, Icon::Stop, STOPPED),
        End::Failed => callout(p, Callout::Error, FAILED).mx(px(reply::PAD_X)),
    }
}

/// Prose between fences, drawn as Markdown in the reply's type and the palette's colors.
fn prose(id: ElementId, p: Palette, text: String) -> Div {
    typed(div(), reply::TEXT)
        .px(px(reply::PAD_X))
        .text_color(rgb(p.text))
        .child(
            TextView::markdown(id, text)
                .style(reply_style(p))
                .markdown_raw_html(false)
                .image_source(no_fetch)
                .on_link_click(open_web_link),
        )
}

/// The text view's look for a reply: palette colors, the block gap between paragraphs, inline
/// code in 13 px code type on the surface, and list markers in the text color.
pub(crate) fn reply_style(p: Palette) -> TextViewStyle {
    let selection = Hsla {
        a: SELECTION_ALPHA,
        ..hsla(p.accent)
    };
    let inline_code = StyleRefinement::default()
        .font_family(MONO)
        .text_size(px(reply::CODE_SIZE))
        .bg(hsla(p.surface))
        .px(px(reply::CODE_PAD_X))
        .py(px(reply::CODE_PAD_Y))
        .rounded(px(reply::CODE_RADIUS));
    TextViewStyle::default()
        .with_foreground(hsla(p.text))
        .with_muted_foreground(hsla(p.text_muted))
        .with_link(hsla(p.primary))
        .with_selection(selection)
        .with_code_background(hsla(p.surface))
        .with_border(hsla(p.border))
        .with_paragraph_gap(rems(reply::BLOCK_GAP / REM))
        .with_inline_code(HighlightStyle {
            background_color: Some(hsla(p.surface)),
            ..HighlightStyle::default()
        })
        .with_inline_code_style(inline_code)
        .with_list_style(
            StyleRefinement::default()
                .min_w(px(reply::LIST_INDENT))
                .text_color(hsla(p.text)),
        )
        .with_dark(p == DARK)
}

/// An image in a reply never loads: a reply is the agent's text, not a page to fetch from.
fn no_fetch(_: &SharedUri) -> ImageSource {
    ImageSource::Resource(Resource::Embedded(SharedString::default()))
}

/// Opens a link in a reply in the browser, when it is a web link.
fn open_web_link(url: &SharedString, _: &ClickEvent, _: &mut Window, cx: &mut App) {
    if is_web_link(url) {
        cx.open_url(url);
    }
}

/// Whether a link goes to the web. Other schemes, such as files or app links, stay closed, and
/// so does a web link holding what a URL never holds raw: the system hands the link to the
/// browser on its command line, where a space or a quote could add words of its own.
fn is_web_link(url: &str) -> bool {
    ["http://", "https://"].iter().any(|scheme| {
        url.get(..scheme.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(scheme))
            && url
                .get(scheme.len()..)
                .is_some_and(|rest| !rest.is_empty() && rest.chars().all(url_char))
    })
}

/// A character a URL may hold raw. Letters outside ASCII pass, as browsers take them.
fn url_char(c: char) -> bool {
    !c.is_whitespace()
        && !c.is_control()
        && !matches!(c, '"' | '<' | '>' | '\\' | '^' | '`' | '{' | '|' | '}')
}

/// A fenced code block: the header with its label and Copy, then the code, which scrolls
/// sideways rather than wrap.
fn code_view(id: &ElementId, p: Palette, Code { label, text, open }: Code) -> Div {
    let header = typed(div(), code_block::HEADER_TEXT)
        .flex()
        .items_center()
        .justify_between()
        .h(px(code_block::HEADER))
        .pl(px(code_block::HEADER_PAD_LEFT))
        .pr(px(code_block::HEADER_PAD_RIGHT))
        .font_family(MONO)
        .text_color(rgb(p.text_faint))
        .child(div().min_w_0().truncate().child(label))
        .child(
            copy_text(p, part(id, "copy"), text.clone())
                .enabled(!open)
                .on_ground(code_fill(p)),
        );
    let body = typed(div(), code_block::TEXT)
        .id(part(id, "body"))
        .overflow_x_scroll()
        .pt(px(code_block::PAD_TOP))
        .px(px(code_block::PAD_X))
        .pb(px(code_block::PAD_BOTTOM))
        .font_family(MONO)
        .text_color(rgb(p.text))
        .whitespace_nowrap()
        .child(SelectableText::new(part(id, "text"), text));
    div()
        .mx(px(code_block::MARGIN_X))
        .rounded(px(code_block::RADIUS))
        .bg(rgb(code_fill(p)))
        .overflow_hidden()
        .flex()
        .flex_col()
        .child(header)
        .child(body)
}

/// A code block's fill. Its header's Copy leaves its focus ring's gap in it, since the ring
/// paints that gap rather than letting the block show through.
const fn code_fill(p: Palette) -> u32 {
    p.surface
}

/// A small ghost Copy that puts `text` on the clipboard and says `Copied` for a moment.
fn copy_text(p: Palette, id: ElementId, text: String) -> CopyButton {
    CopyButton::new(id, p, text, Tone::Ghost, tokens::button::SMALL)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ch_ui::LIGHT;

    #[test]
    fn a_code_block_is_its_own_ground_in_both_themes() {
        for p in [LIGHT, ch_ui::DARK] {
            assert_ne!(code_fill(p), p.bg);
            assert_eq!(code_fill(p), p.surface);
        }
    }

    fn prose_block() -> Block {
        Block::Prose("Two changes fix the race:".to_owned())
    }

    fn code_block_of(open: bool) -> Block {
        Block::Code(Code {
            label: "rust".to_owned(),
            text: "self.writer.settled().await?;".to_owned(),
            open,
        })
    }

    fn writing() -> End {
        End::Going(Doing {
            state: State::Writing,
            words: "Writing".into(),
            elapsed: None,
        })
    }

    #[test]
    fn the_line_under_a_reply_sits_where_the_board_puts_it() {
        let prose = above(Some(&prose_block()));
        let code = above(Some(&code_block_of(true)));
        // Writing straight under the text, and under a code block one block gap down.
        assert!(end_gap(prose, &writing()).abs() < f32::EPSILON);
        assert!((end_gap(code, &writing()) - reply::BLOCK_GAP).abs() < f32::EPSILON);
        // A finished reply's Copy close under its text.
        let complete = End::Complete { held: true };
        assert!((end_gap(prose, &complete) - reply::FOOT_TOP).abs() < f32::EPSILON);
        // Stopped straight under the partial text; the failure callout one block gap down.
        assert!(end_gap(prose, &End::Stopped).abs() < f32::EPSILON);
        assert!((end_gap(prose, &End::Failed) - reply::BLOCK_GAP).abs() < f32::EPSILON);
        // Nothing arrived: the line stands alone.
        assert_eq!(above(None), Above::Nothing);
        assert!(end_gap(Above::Nothing, &End::Failed).abs() < f32::EPSILON);
    }

    #[test]
    fn a_line_worth_timing_keys_its_clock_by_what_it_times() {
        let line = Now {
            state: State::Working,
            words: "Running a shell command".into(),
            since: Some("tool-t7".into()),
        };
        let doing = Doing::new(line, |since| ElementId::from(format!("s1/{since}")));
        assert_eq!(doing.state, State::Working);
        assert_eq!(doing.words, SharedString::from("Running a shell command"));
        assert_eq!(
            doing.elapsed,
            Some(Elapsed::Since(ElementId::from("s1/tool-t7".to_owned())))
        );
        let untimed = Now {
            state: State::Writing,
            words: "Writing".into(),
            since: None,
        };
        let doing = Doing::new(untimed, |_| {
            unreachable!("a line without a clock keys none")
        });
        assert_eq!(doing.elapsed, None);
    }

    #[test]
    fn only_web_links_open() {
        assert!(is_web_link("https://example.com/a"));
        assert!(is_web_link("HTTP://example.com"));
        assert!(!is_web_link("file:///C:/Windows/notepad.exe"));
        assert!(!is_web_link("javascript:alert(1)"));
        assert!(!is_web_link("http"));
        assert!(!is_web_link(""));
        assert!(!is_web_link("ñttps://example.com"));
        assert!(!is_web_link("https://"));
    }

    #[test]
    fn a_web_link_that_could_break_out_of_the_browsers_command_line_stays_closed() {
        // Text outside any language stays open; only what a URL never holds raw is refused.
        assert!(is_web_link(
            "https://vi.wikipedia.org/wiki/Việt_Nam?q=a%20b#x"
        ));
        for url in [
            "https://example.com\" --flag",
            "https://example.com --flag",
            "https://example.com\t",
            "https://example.com\n",
            "https://example.com\u{7f}",
            "https://example.com/<a>",
            "https://example.com/a^b",
            "https://example.com/a|b",
            "https://example.com/a\\b",
            "https://example.com/`a`",
            "https://example.com/{a}",
        ] {
            assert!(!is_web_link(url), "{url:?}");
        }
    }

    #[test]
    fn the_reply_style_takes_the_palette_and_the_board_sizes() {
        for p in [LIGHT, DARK] {
            let style = reply_style(p);
            assert_eq!(style.foreground(), hsla(p.text));
            // Code sits on the surface, not the kit's accent.
            assert_eq!(style.code_background(), hsla(p.surface));
            assert_eq!(style.inline_code().background_color, Some(hsla(p.surface)));
            assert!((style.selection().a - SELECTION_ALPHA).abs() < f32::EPSILON);
            assert_eq!(style.paragraph_gap(), rems(0.5));
            assert_eq!(
                style.inline_code_style().text.font_size,
                Some(px(reply::CODE_SIZE).into())
            );
            assert_eq!(style.is_dark(), p == DARK);
        }
    }

    #[test]
    fn the_failure_says_what_happened_what_is_kept_and_what_to_do() {
        assert!(FAILED.contains("exited"));
        assert!(FAILED.contains("text above"));
        // Nothing can be sent once the agent has exited, so the way on is a new session.
        assert!(FAILED.contains("Start a new session"));
        assert!(!FAILED.contains("  "));
    }
}
