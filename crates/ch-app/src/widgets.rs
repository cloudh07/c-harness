//! Small styled pieces shared by the views, so every screen uses the same palette rules.

use ch_ui::tokens::{self, ControlSize};
use ch_ui::{Palette, Shadow, Status};
use gpui_kit::base::{Button, ColorTokens, Theme, ThemeAppearance};
use gpui_kit::{
    AnyElement, AnyView, App, AppContext, BoxShadow, Context, Div, ElementId, FontWeight, Hsla,
    InteractiveElement, IntoElement, ParentElement, Render, SharedString, Stateful,
    StatefulInteractiveElement, Styled, Svg, Window, div, point, px, rgb, transparent_black,
};

use crate::assets::{Icon, icon};
pub use crate::button_look::Tone;
use crate::button_look::{Look, Press, Shown, look};
use crate::ring::{ring, still};

#[cfg(target_os = "windows")]
pub const MONO: &str = "Consolas";
#[cfg(target_os = "macos")]
pub const MONO: &str = "Menlo";
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub const MONO: &str = "DejaVu Sans Mono";

/// How strongly selected text takes the accent behind it.
pub(crate) const SELECTION_ALPHA: f32 = 0.35;
/// An icon beside a button label.
const LABEL_ICON: f32 = 14.0;
/// An icon alone in a square button.
const ICON_SIZE: f32 = 16.0;
/// Names the button around an icon, so the icon can follow the label color on hover.
const BUTTON_GROUP: &str = "ch-button";
/// Moves a button label down from the center of its line box, so the label reads centered by its
/// cap height rather than by its line box. Tuned from captures of the gallery; zero until measured.
const LABEL_NUDGE: f32 = 0.0;
/// A callout's top and bottom padding, from the board; it falls between two steps of the
/// space scale.
const CALLOUT_PAD_Y: f32 = 10.0;
/// Drops a callout's icon onto its first line of text.
const CALLOUT_ICON_TOP: f32 = 2.0;

pub(crate) fn hsla(hex: u32) -> Hsla {
    rgb(hex).into()
}

/// Points gpui-base's own components (text inputs, selection) at the app palette.
pub fn sync_theme(p: Palette, dark: bool, cx: &mut App) {
    let mut colors = if dark {
        ColorTokens::dark()
    } else {
        ColorTokens::light()
    };
    colors.background = hsla(p.bg);
    colors.foreground = hsla(p.text);
    colors.surface = hsla(p.elevated);
    colors.surface_foreground = hsla(p.text);
    colors.muted = hsla(p.hover);
    colors.muted_foreground = hsla(p.text_muted);
    colors.destructive = hsla(p.danger);
    colors.border = hsla(p.border);
    colors.input = hsla(p.border);
    colors.accent = hsla(p.accent);
    colors.ring = hsla(p.accent);
    colors.primary = hsla(p.primary);
    colors.primary_foreground = hsla(p.on_primary);
    colors.selection = Hsla {
        a: SELECTION_ALPHA,
        ..hsla(p.accent)
    };
    let theme = Theme::global_mut(cx);
    theme.appearance = if dark {
        ThemeAppearance::Dark
    } else {
        ThemeAppearance::Light
    };
    theme.tokens.colors = colors;
}

/// One short line that names what a control does.
pub struct Tip {
    text: SharedString,
    palette: Palette,
}

impl Render for Tip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;
        div()
            .px_2()
            .py_1()
            .rounded_md()
            .border_1()
            .border_color(rgb(p.border_strong))
            .bg(rgb(p.elevated))
            .text_xs()
            .text_color(rgb(p.text))
            .child(self.text.clone())
    }
}

/// A builder for `.tooltip()`.
pub fn tip(
    p: Palette,
    text: impl Into<SharedString>,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text = text.into();
    move |_, cx| {
        let text = text.clone();
        cx.new(|_| Tip { text, palette: p }).into()
    }
}

/// Paints `look` onto a button or onto one of its state styles.
fn dress<S: Styled>(s: S, look: Look) -> S {
    let s = match look.fill {
        Some(fill) => s.bg(rgb(fill)),
        None => s,
    };
    s.border_color(look.border.map_or(transparent_black(), hsla))
        .text_color(rgb(look.text))
}

/// The keyboard focus ring: a 2 px line in the accent, [`tokens::focus::OFFSET`] outside the
/// edge.
///
/// GPUI has no outline, so the ring is two drop shadows: the accent, then `ground` over its inner
/// part to open the gap. The gap therefore shows `ground`, not what is really under the button,
/// and the ring's outer corners keep the button's radius instead of growing with it.
fn focus_ring(p: Palette, ground: u32) -> Vec<BoxShadow> {
    focus_ring_at(p, ground, tokens::focus::OFFSET)
}

/// The focus ring `offset` px outside the edge, as in [`focus_ring`]. Both shadows are filled
/// shapes, so whatever carries the ring paints its own fill over them.
pub fn focus_ring_at(p: Palette, ground: u32, offset: f32) -> Vec<BoxShadow> {
    let shadow = |color: u32, spread: f32| BoxShadow {
        color: hsla(color),
        offset: point(px(0.0), px(0.0)),
        blur_radius: px(0.0),
        spread_radius: px(spread),
        inset: false,
    };
    vec![
        shadow(p.accent, offset + tokens::focus::RING),
        shadow(ground, offset),
    ]
}

/// The palette's drop shadows as GPUI draws them, the first underneath.
pub fn drop_shadows(list: &[Shadow]) -> Vec<BoxShadow> {
    list.iter()
        .map(|s| BoxShadow {
            color: Hsla {
                a: s.opacity(),
                ..hsla(s.color)
            },
            offset: point(px(0.0), px(f32::from(s.y))),
            blur_radius: px(f32::from(s.blur)),
            spread_radius: px(0.0),
            inset: false,
        })
        .collect()
}

/// Draws the focus ring with its gap in `ground`. Buttons assume they sit on the window
/// background; one on a surface or a card says so with this.
pub fn on_ground(button: Button, p: Palette, ground: u32) -> Button {
    button.focus_visible(move |s| s.shadow(focus_ring(p, ground)))
}

/// Keeps a button out of sight until the pointer is over `group` or the button has keyboard
/// focus, as a finished reply's Copy does. Focus brings the ring with it.
pub(crate) fn shown_on_hover(button: Button, p: Palette, group: &'static str) -> Button {
    button
        .opacity(0.0)
        .group_hover(group, |s| s.opacity(1.0))
        .focus_visible(move |s| s.opacity(1.0).shadow(focus_ring(p, p.bg)))
}

/// Rest colors, and the hover, press and focus styles of a button that can be used.
fn paint(p: Palette, base: Button, tone: Tone, enabled: bool) -> Button {
    let base = dress(base, look(p, tone, Press::Rest));
    if !enabled {
        return base.opacity(tokens::disabled::OPACITY);
    }
    let base = base
        .cursor_pointer()
        .hover(move |s| dress(s, look(p, tone, Press::Hover)))
        .active(move |s| dress(s, look(p, tone, Press::Pressed)));
    on_ground(base, p, p.bg)
}

/// The box every text button is drawn in: its height, padding, corners and label type.
fn frame(id: impl Into<ElementId>, size: ControlSize, enabled: bool) -> Button {
    Button::new(id)
        .disabled(!enabled)
        .group(BUTTON_GROUP)
        .h(px(size.height))
        .px(px(size.pad_x))
        .gap(px(tokens::space::ICON_GAP))
        .rounded(px(size.radius))
        .border_1()
        .text_size(px(size.label.size))
        .line_height(px(size.label.line))
        .font_weight(FontWeight::MEDIUM)
}

fn label(text: impl Into<SharedString>) -> Div {
    div().relative().top(px(LABEL_NUDGE)).child(text.into())
}

/// An icon in a `tone` button. A ghost button's label darkens under the pointer, so its icon
/// follows. A press keeps the pointer over the button, so the hover color also covers it.
fn button_icon(p: Palette, glyph: Icon, size: f32, tone: Tone) -> Svg {
    let rest = look(p, tone, Press::Rest).text;
    let hover = look(p, tone, Press::Hover).text;
    icon(glyph, px(size), rest).group_hover(BUTTON_GROUP, move |s| s.text_color(rgb(hover)))
}

/// A text button in the app style, at the medium size. The caller adds `on_click`; a disabled
/// button drops it.
pub fn button(
    p: Palette,
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    tone: Tone,
    enabled: bool,
) -> Button {
    sized_button(p, id, text, tone, tokens::button::MEDIUM, enabled)
}

/// A text button at one of the [`tokens::button`] sizes.
pub fn sized_button(
    p: Palette,
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    tone: Tone,
    size: ControlSize,
    enabled: bool,
) -> Button {
    paint(
        p,
        frame(id, size, enabled).child(label(text)),
        tone,
        enabled,
    )
}

/// A text button with a leading icon.
pub fn icon_text_button(
    p: Palette,
    id: impl Into<ElementId>,
    glyph: Icon,
    text: impl Into<SharedString>,
    tone: Tone,
    enabled: bool,
) -> Button {
    let base = frame(id, tokens::button::MEDIUM, enabled)
        .child(button_icon(p, glyph, LABEL_ICON, tone))
        .child(label(text));
    paint(p, base, tone, enabled)
}

/// A small ghost button that opens a choice: `lead` if there is one, the words, and a chevron,
/// as the composer's mode and model are drawn.
pub fn menu_button(
    p: Palette,
    id: impl Into<ElementId>,
    lead: Option<AnyElement>,
    text: impl Into<SharedString>,
    enabled: bool,
) -> Button {
    let base = frame(id, tokens::button::SMALL, enabled)
        .children(lead)
        .child(label(text))
        .child(button_icon(p, Icon::ChevronDown, LABEL_ICON, Tone::Ghost));
    paint(p, base, Tone::Ghost, enabled)
}

/// What a text button says: its words, with an icon before them or not.
#[derive(Clone, Debug)]
pub struct Face {
    glyph: Option<Icon>,
    text: SharedString,
}

impl Face {
    /// Words alone.
    pub fn text(text: impl Into<SharedString>) -> Self {
        Self {
            glyph: None,
            text: text.into(),
        }
    }

    /// Words with `glyph` before them.
    pub fn icon(glyph: Icon, text: impl Into<SharedString>) -> Self {
        Self {
            glyph: Some(glyph),
            text: text.into(),
        }
    }
}

/// Where a button's action stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Run {
    /// It can be pressed.
    Ready,
    /// It cannot be pressed now, and looks it.
    Unavailable,
    /// Its action is in flight. The ring and the verb show, it takes no clicks, and it keeps its
    /// full color: it is working, not unavailable.
    InFlight,
}

impl Run {
    /// An action in flight wins over one that cannot start now, so a button that is landing
    /// keeps its colors even though a second landing is not allowed.
    pub fn of(enabled: bool, in_flight: bool) -> Self {
        match (in_flight, enabled) {
            (true, _) => Run::InFlight,
            (false, true) => Run::Ready,
            (false, false) => Run::Unavailable,
        }
    }
}

/// Lays `faces` over one another in one grid cell and shows only the one at `shown`. A hidden
/// face keeps its place in the layout, so the stack is as wide as its widest face whichever one
/// shows, and a button that changes face keeps its width.
fn stack(faces: impl IntoIterator<Item = Div>, shown: usize) -> Div {
    (0..)
        .zip(faces)
        .fold(div().grid().grid_cols_max_content(1), |stack, (i, face)| {
            let face = face
                .col_start(1)
                .row_start(1)
                .flex()
                .items_center()
                .justify_center()
                .gap(px(tokens::space::ICON_GAP));
            stack.child(if i == shown { face } else { face.invisible() })
        })
}

/// A face's icon and words, drawn in `tone`.
fn face_content(p: Palette, face: &Face, tone: Tone) -> Div {
    div()
        .children(
            face.glyph
                .map(|glyph| button_icon(p, glyph, LABEL_ICON, tone)),
        )
        .child(label(face.text.clone()))
}

/// The ring and the verb in progress. The ring turns only while it shows: a hidden one is still
/// laid out, and a turning ring would ask for a new frame on every frame.
fn busy_content(p: Palette, busy: SharedString, tone: Tone, turning: bool) -> Div {
    let color = look(p, tone, Press::Rest).text;
    let mark = if turning {
        ring("ring", ch_ui::ring::MD, color).into_any_element()
    } else {
        still(ch_ui::ring::MD, color).into_any_element()
    };
    div().child(mark).child(label(busy))
}

/// The rest face and the busy face stacked in a `size` frame, showing the busy one when
/// `in_flight`. Each face is laid out in both states, so the frame keeps one width.
fn busy_frame(
    p: Palette,
    id: impl Into<ElementId>,
    rest: &Face,
    busy: SharedString,
    tone: Tone,
    size: ControlSize,
    run: Run,
) -> Button {
    let in_flight = run == Run::InFlight;
    let shown_text = if in_flight {
        busy.clone()
    } else {
        rest.text.clone()
    };
    let faces = [
        face_content(p, rest, tone),
        busy_content(p, busy, tone, in_flight),
    ];
    frame(id, size, run == Run::Ready)
        .accessibility_label(shown_text)
        .child(stack(faces, usize::from(in_flight)))
}

/// A button that can show its action in flight, at the medium size: `rest` while it waits, then
/// the ring and `busy`, the verb in progress, while it runs. It is as wide in both states. The
/// caller adds `on_click`; a button that is not [`Run::Ready`] drops it.
pub fn busy_button(
    p: Palette,
    id: impl Into<ElementId>,
    rest: &Face,
    busy: impl Into<SharedString>,
    tone: Tone,
    run: Run,
) -> Button {
    sized_busy_button(p, id, rest, busy, tone, tokens::button::MEDIUM, run)
}

pub fn sized_busy_button(
    p: Palette,
    id: impl Into<ElementId>,
    rest: &Face,
    busy: impl Into<SharedString>,
    tone: Tone,
    size: ControlSize,
    run: Run,
) -> Button {
    finish(
        p,
        busy_frame(p, id, rest, busy.into(), tone, size, run),
        tone,
        run,
    )
}

/// The Copy button's two faces: what it offers, then what it says for a moment once it is done.
fn copy_faces() -> [Face; 2] {
    [
        Face::icon(Icon::Copy, "Copy"),
        Face::icon(Icon::Check, "Copied"),
    ]
}

/// A Copy button: `Copy` at rest, then a tick and `Copied` while `copied` is set, which the
/// caller holds for [`tokens::motion::DONE_MS`]. The copy finishes at once, so there is no ring.
/// Both faces are laid out, so it keeps its width. The caller adds `on_click`; a disabled button
/// drops it, as a code block's does until its closing fence arrives.
pub fn copy_button(
    p: Palette,
    id: impl Into<ElementId>,
    tone: Tone,
    size: ControlSize,
    copied: bool,
    enabled: bool,
) -> Button {
    let [rest, done] = copy_faces();
    let shown = if copied { &done } else { &rest };
    let faces = [face_content(p, &rest, tone), face_content(p, &done, tone)];
    let base = frame(id, size, enabled)
        .accessibility_label(shown.text.clone())
        .child(stack(faces, usize::from(copied)));
    paint(p, base, tone, enabled)
}

/// Colors a framed control for where its action stands. One in flight keeps its rest colors and
/// takes no hover or press look; it is working, not unavailable.
fn finish(p: Palette, base: Button, tone: Tone, run: Run) -> Button {
    match run {
        Run::InFlight => dress(base, look(p, tone, Press::Rest)),
        Run::Ready | Run::Unavailable => paint(p, base, tone, run == Run::Ready),
    }
}

/// A control held in `shown` for the gallery, so hover, press and focus can be seen without a
/// pointer or a keyboard. `framed` draws the control, uncolored, for a [`Run`].
fn hold(p: Palette, tone: Tone, shown: Shown, framed: impl Fn(Run) -> Button) -> Button {
    match shown {
        Shown::Default => finish(p, framed(Run::Ready), tone, Run::Ready),
        Shown::Hover | Shown::Pressed => dress(framed(Run::Ready), look(p, tone, shown.press())),
        Shown::Focused => {
            dress(framed(Run::Ready), look(p, tone, Press::Rest)).shadow(focus_ring(p, p.bg))
        }
        Shown::Loading => finish(p, framed(Run::InFlight), tone, Run::InFlight),
        Shown::Disabled => finish(p, framed(Run::Unavailable), tone, Run::Unavailable),
    }
}

/// The prompt chip's box: a pressable chip, taller than a label chip. While its prompt is sent
/// the ring comes before the words, and the chip grows by the ring, as the board's state matrix
/// draws it. Only buttons keep their width while they work.
fn chip_frame(p: Palette, id: impl Into<ElementId>, text: SharedString, run: Run) -> Button {
    let color = look(p, Tone::Chip, Press::Rest).text;
    frame(id, tokens::chip::PROMPT, run == Run::Ready)
        .accessibility_label(text.clone())
        .children((run == Run::InFlight).then(|| ring("ring", ch_ui::ring::SM, color)))
        .child(label(text))
}

/// A prompt chip: a suggested prompt sent with one press. The caller adds `on_click`; a chip that
/// is not [`Run::Ready`] drops it.
pub fn prompt_chip(
    p: Palette,
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    run: Run,
) -> Button {
    finish(p, chip_frame(p, id, text.into(), run), Tone::Chip, run)
}

/// A prompt chip held in one state for the gallery.
pub fn prompt_specimen(
    p: Palette,
    id: impl Into<ElementId>,
    text: &'static str,
    shown: Shown,
) -> Button {
    let id = id.into();
    hold(p, Tone::Chip, shown, |run| {
        chip_frame(p, id.clone(), text.into(), run)
    })
}

/// A square button that shows only an icon, at the medium size. `label` is read by screen
/// readers and shown as the tooltip, so the icon never has to explain itself.
pub fn icon_button(
    p: Palette,
    id: impl Into<ElementId>,
    glyph: Icon,
    label: &'static str,
    tone: Tone,
    enabled: bool,
) -> Button {
    sized_icon_button(p, id, glyph, label, tone, tokens::button::MEDIUM, enabled)
}

/// An icon-only button as wide as it is tall, at one of the [`tokens::button`] sizes, whose
/// tooltip is its label.
pub fn sized_icon_button(
    p: Palette,
    id: impl Into<ElementId>,
    glyph: Icon,
    label: &'static str,
    tone: Tone,
    size: ControlSize,
    enabled: bool,
) -> Button {
    quiet_icon_button(p, id, glyph, label, tone, size, enabled).tooltip(tip(p, label))
}

/// [`sized_icon_button`] with no tooltip yet, for a button whose tooltip says more than its
/// name. An element takes one tooltip, so the caller sets it once.
pub fn quiet_icon_button(
    p: Palette,
    id: impl Into<ElementId>,
    glyph: Icon,
    label: &'static str,
    tone: Tone,
    size: ControlSize,
    enabled: bool,
) -> Button {
    let base = Button::new(id)
        .disabled(!enabled)
        .group(BUTTON_GROUP)
        .flex_none()
        .size(px(size.height))
        .rounded(px(size.radius))
        .border_1()
        .accessibility_label(label)
        .child(button_icon(p, glyph, ICON_SIZE, tone));
    paint(p, base, tone, enabled)
}

/// A text button held in one state for the gallery, so hover, press and focus can be seen
/// without a pointer or a keyboard. `busy` is the label it shows while loading. Every state is
/// drawn with both faces laid out, so a row of states shows the button keeping its width.
pub fn specimen(
    p: Palette,
    id: impl Into<ElementId>,
    text: &'static str,
    busy: &'static str,
    tone: Tone,
    size: ControlSize,
    shown: Shown,
) -> Button {
    let rest = Face::text(text);
    let id = id.into();
    hold(p, tone, shown, |run| {
        busy_frame(p, id.clone(), &rest, busy.into(), tone, size, run)
    })
}

/// A text button held in one state for the gallery, as wide as the live one: unlike
/// [`specimen`] it lays out only its words, so it sits in a row where the live button would.
pub fn held_button(
    p: Palette,
    id: impl Into<ElementId>,
    text: &'static str,
    tone: Tone,
    size: ControlSize,
    shown: Shown,
) -> Button {
    let id = id.into();
    hold(p, tone, shown, |run| {
        frame(id.clone(), size, run == Run::Ready).child(label(text))
    })
}

/// A labelled input. The input draws its own text; this draws the box around it.
pub fn field(
    p: Palette,
    label: &'static str,
    hint: Option<&'static str>,
    input: impl IntoElement,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(label))
        .child(
            div()
                .w_full()
                .px_2()
                .py(px(6.0))
                .rounded_md()
                .border_1()
                .border_color(rgb(p.border))
                .bg(rgb(p.elevated))
                .text_sm()
                .child(input),
        )
        .children(hint.map(|hint| muted(p, hint)))
}

pub fn section(title: impl Into<SharedString>) -> Div {
    div()
        .pt_4()
        .text_base()
        .font_weight(FontWeight::SEMIBOLD)
        .child(title.into())
}

/// A small label above a group of rows, as in a sidebar or side panel.
pub fn eyebrow(p: Palette, text: impl Into<SharedString>) -> Div {
    div()
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(p.text_muted))
        .child(text.into())
}

pub fn muted(p: Palette, text: impl Into<SharedString>) -> Div {
    div()
        .text_xs()
        .text_color(rgb(p.text_muted))
        .child(text.into())
}

/// What a callout says about the state it reports: a note, a warning, or an error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Callout {
    Note,
    Warning,
    Error,
}

impl Callout {
    /// The three kinds, in the board's order.
    pub const ALL: [Callout; 3] = [Callout::Note, Callout::Warning, Callout::Error];

    /// Reads the kind from the color a caller passes, so the screens keep their calls. Red is an
    /// error, amber and the near-cap color are a warning, and any other color is a note.
    fn from_color(p: Palette, color: u32) -> Self {
        if color == p.danger || color == p.status(Status::Error) {
            Callout::Error
        } else if color == p.signal
            || color == p.status(Status::NeedsYou)
            || color == p.status(Status::NearCap)
        {
            Callout::Warning
        } else {
            Callout::Note
        }
    }

    fn icon(self, p: Palette) -> (Icon, u32) {
        match self {
            Callout::Note => (Icon::Info, p.text_muted),
            Callout::Warning => (Icon::Warning, p.signal),
            Callout::Error => (Icon::Warning, p.danger),
        }
    }
}

/// The frame every callout shares: the surface color, the kind's icon on the first line, and the
/// text in the text color after it.
fn callout_frame(p: Palette, kind: Callout) -> Div {
    let (glyph, tint) = kind.icon(p);
    let ui = tokens::text::UI;
    div()
        .flex()
        .items_start()
        .gap(px(tokens::space::SCALE[3]))
        .px(px(tokens::space::SCALE[4]))
        .py(px(CALLOUT_PAD_Y))
        .rounded(px(tokens::radius::CONTROL))
        .bg(rgb(p.surface))
        .text_color(rgb(p.text))
        .text_size(px(ui.size))
        .line_height(px(ui.line))
        .child(icon(glyph, px(ICON_SIZE), tint).mt(px(CALLOUT_ICON_TOP)))
}

/// A callout as the board writes one: plain sentences, no title. An error says what happened,
/// then what to do.
pub fn callout(p: Palette, kind: Callout, text: impl Into<SharedString>) -> Div {
    callout_frame(p, kind).child(div().min_w_0().child(text.into()))
}

/// A callout with a title over its body, for the screens that still name the notice. `color`
/// picks the kind; the text stays in the text color.
pub fn banner(
    p: Palette,
    color: u32,
    title: impl Into<SharedString>,
    body: impl Into<SharedString>,
) -> Div {
    callout_frame(p, Callout::from_color(p, color)).child(
        div()
            .flex()
            .flex_col()
            .min_w_0()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(title.into()))
            .child(div().child(body.into())),
    )
}

/// A card that groups one part of a session: checks, the diff, the landing.
pub fn card(p: Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .p_3()
        .rounded_lg()
        .border_1()
        .border_color(rgb(p.border))
        .bg(rgb(p.surface))
}

pub fn mono_block(
    p: Palette,
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
) -> Stateful<Div> {
    div()
        .id(id)
        .max_h(px(320.0))
        .overflow_y_scroll()
        .p_2()
        .rounded_md()
        .bg(rgb(p.bg))
        .font_family(MONO)
        .text_xs()
        .child(gpui_kit::base::SelectableText::new("mono", text.into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ch_ui::{DARK, LIGHT};

    #[test]
    fn a_callout_takes_its_kind_from_the_color_it_is_given() {
        for p in [LIGHT, DARK] {
            assert_eq!(Callout::from_color(p, p.danger), Callout::Error);
            assert_eq!(
                Callout::from_color(p, p.status(Status::Error)),
                Callout::Error
            );
            assert_eq!(Callout::from_color(p, p.signal), Callout::Warning);
            assert_eq!(
                Callout::from_color(p, p.status(Status::NearCap)),
                Callout::Warning
            );
            assert_eq!(
                Callout::from_color(p, p.status(Status::Done)),
                Callout::Note
            );
            assert_eq!(Callout::from_color(p, p.accent), Callout::Note);
        }
    }

    #[test]
    fn only_warnings_and_errors_color_their_icon() {
        for p in [LIGHT, DARK] {
            assert_eq!(Callout::Note.icon(p), (Icon::Info, p.text_muted));
            assert_eq!(Callout::Warning.icon(p).1, p.signal);
            assert_eq!(Callout::Error.icon(p).1, p.danger);
        }
    }

    #[test]
    fn an_action_in_flight_shows_as_running_even_when_it_cannot_start_again() {
        assert_eq!(Run::of(true, true), Run::InFlight);
        assert_eq!(Run::of(false, true), Run::InFlight);
    }

    #[test]
    fn an_action_at_rest_is_ready_only_when_it_is_allowed() {
        assert_eq!(Run::of(true, false), Run::Ready);
        assert_eq!(Run::of(false, false), Run::Unavailable);
    }
}
