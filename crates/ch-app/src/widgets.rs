//! Small styled pieces shared by the views, so every screen uses the same palette rules.

use ch_ui::tokens::{self, ControlSize};
use ch_ui::{Palette, Status};
use gpui_kit::base::{Button, ColorTokens, Theme, ThemeAppearance};
use gpui_kit::{
    AnyView, App, AppContext, BoxShadow, Context, Div, ElementId, FontWeight, Hsla,
    InteractiveElement, IntoElement, ParentElement, Render, SharedString, Stateful,
    StatefulInteractiveElement, Styled, Svg, Window, div, point, px, rgb, transparent_black,
};

use crate::assets::{Icon, icon};
pub use crate::button_look::Tone;
use crate::button_look::{Look, Press, Shown, look};
use crate::ring::ring;

#[cfg(target_os = "windows")]
pub const MONO: &str = "Consolas";
#[cfg(target_os = "macos")]
pub const MONO: &str = "Menlo";
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub const MONO: &str = "DejaVu Sans Mono";

const SELECTION_ALPHA: f32 = 0.35;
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

fn hsla(hex: u32) -> Hsla {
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
    let shadow = |color: u32, spread: f32| BoxShadow {
        color: hsla(color),
        offset: point(px(0.0), px(0.0)),
        blur_radius: px(0.0),
        spread_radius: px(spread),
        inset: false,
    };
    vec![
        shadow(p.accent, tokens::focus::OFFSET + tokens::focus::RING),
        shadow(ground, tokens::focus::OFFSET),
    ]
}

/// Draws the focus ring with its gap in `ground`. Buttons assume they sit on the window
/// background; one on a surface or a card says so with this.
pub fn on_ground(button: Button, p: Palette, ground: u32) -> Button {
    button.focus_visible(move |s| s.shadow(focus_ring(p, ground)))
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

/// A button whose action is in flight. The ring takes the icon's place and `text` says what is
/// happening. It takes no clicks, and it keeps its full color: it is working, not unavailable.
pub fn busy_button(
    p: Palette,
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    tone: Tone,
) -> Button {
    sized_busy_button(p, id, text, tone, tokens::button::MEDIUM)
}

fn sized_busy_button(
    p: Palette,
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    tone: Tone,
    size: ControlSize,
) -> Button {
    let rest = look(p, tone, Press::Rest);
    let base = frame(id, size, false)
        .child(ring("ring", ch_ui::ring::MD, rest.text))
        .child(label(text));
    dress(base, rest)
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

/// An icon-only button as wide as it is tall, at one of the [`tokens::button`] sizes.
pub fn sized_icon_button(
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
        .tooltip(tip(p, label))
        .child(button_icon(p, glyph, ICON_SIZE, tone));
    paint(p, base, tone, enabled)
}

/// A text button held in one state for the gallery, so hover, press and focus can be seen
/// without a pointer or a keyboard. `busy` is the label it shows while loading.
pub fn specimen(
    p: Palette,
    id: impl Into<ElementId>,
    text: &'static str,
    busy: &'static str,
    tone: Tone,
    size: ControlSize,
    shown: Shown,
) -> Button {
    let colors = look(p, tone, shown.press());
    match shown {
        Shown::Default => sized_button(p, id, text, tone, size, true),
        Shown::Hover | Shown::Pressed => dress(frame(id, size, true).child(label(text)), colors),
        Shown::Focused => {
            dress(frame(id, size, true).child(label(text)), colors).shadow(focus_ring(p, p.bg))
        }
        Shown::Loading => sized_busy_button(p, id, busy, tone, size),
        Shown::Disabled => sized_button(p, id, text, tone, size, false),
    }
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

/// What a callout says about the state it reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Callout {
    Note,
    Warning,
    Error,
}

impl Callout {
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
            Callout::Warning => (Icon::TriangleAlert, p.signal),
            Callout::Error => (Icon::TriangleAlert, p.danger),
        }
    }
}

/// A notice on the surface color, with an icon that says whether it is a note, a warning or an
/// error. `color` picks the kind; the text stays in the text color.
pub fn banner(
    p: Palette,
    color: u32,
    title: impl Into<SharedString>,
    body: impl Into<SharedString>,
) -> Div {
    let (glyph, tint) = Callout::from_color(p, color).icon(p);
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
        .child(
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
}
