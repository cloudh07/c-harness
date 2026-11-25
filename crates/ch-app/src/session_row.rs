//! The session row and the list that holds it, as the board's sidebar draws them: a state's
//! mark, a title, a second line and a time, 44 px tall with the second line and 32 px without.
//! Hover is a flat fill that comes at once. A selected row has no fill of its own: the list draws
//! one band behind its rows and moves it to the row picked, so the selection glides from the
//! last row instead of jumping. Keyboard focus is a ring inside the row's edge, where the next
//! row cannot cover it.

use std::sync::Arc;
use std::time::Duration;

use ch_core::SessionState;
use ch_ui::Palette;
use ch_ui::cells::ROW;
use ch_ui::tokens;
use gpui_kit::base::{Button, Spring, spring};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    App, BoxShadow, ClickEvent, Div, ElementId, Hsla, InteractiveElement, IntoElement,
    ParentElement, RenderOnce, SharedString, Styled, Window, div, point, px, rgb,
};

use crate::parts::{lead, tabular};
use crate::view_model::{StatusMark, row_mark, status_word};

/// The board's space between a row's mark and its words.
const GAP: f32 = 8.0;
/// A two-line row starts its words this far below its top edge.
const TWO_LINE_TOP: f32 = 6.0;
/// How far a two-line row's mark sits below its words' top, so it centres on the title's line:
/// three pixels for the 11 px cells, two for the 12 px ring.
const CELLS_DROP: f32 = 3.0;
const RING_DROP: f32 = 2.0;
/// The band moves as a selection does elsewhere in the app; the board gives it no timing.
const GLIDE: Spring = Spring::new(Duration::from_millis(tokens::motion::SNAPPY.response_ms))
    .with_damping(tokens::motion::SNAPPY.damping);

type OnClick = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// A look a gallery specimen holds still, so a state that needs the pointer or the keyboard can
/// be seen without either.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Held {
    Hover,
    Focus,
}

/// One session in a list. Build it with [`SessionRow::new`] and put it in a [`SessionList`],
/// which says whether it is the selected one.
#[derive(IntoElement)]
pub struct SessionRow {
    id: ElementId,
    palette: Palette,
    state: SessionState,
    title: SharedString,
    subtitle: Option<SharedString>,
    meta: Option<SharedString>,
    selected: bool,
    held: Option<Held>,
    reduce_motion: bool,
    on_click: Option<OnClick>,
}

impl SessionRow {
    pub fn new(
        id: impl Into<ElementId>,
        palette: Palette,
        state: SessionState,
        title: impl Into<SharedString>,
        reduce_motion: bool,
    ) -> Self {
        Self {
            id: id.into(),
            palette,
            state,
            title: title.into(),
            subtitle: None,
            meta: None,
            selected: false,
            held: None,
            reduce_motion,
            on_click: None,
        }
    }

    /// The second line, which makes the row two lines tall.
    pub fn subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// A short time or count at the row's right edge, in figures of equal width.
    pub fn meta(mut self, meta: impl Into<SharedString>) -> Self {
        self.meta = Some(meta.into());
        self
    }

    /// Holds a look still for the gallery. A held row is left out of the Tab order.
    pub fn hold(mut self, held: Held) -> Self {
        self.held = Some(held);
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }

    fn height(&self) -> f32 {
        row_height(self.subtitle.is_some())
    }
}

/// A row's height: the board's two-line row with a second line, its one-line row without.
fn row_height(two_lines: bool) -> f32 {
    if two_lines {
        tokens::height::NAV_ROW_TWO_LINE
    } else {
        tokens::height::NAV_ROW
    }
}

/// The colour of a row's second line and its time: faint, and muted on the selected row so they
/// still read on the band.
fn secondary(p: Palette, selected: bool) -> u32 {
    if selected { p.text_muted } else { p.text_faint }
}

/// The fill a row paints itself. Only a hover held for the gallery has one: a live hover comes
/// from the pointer, and the selected row shows the list's band instead.
fn held_fill(p: Palette, selected: bool, held: Option<Held>) -> Option<u32> {
    (held == Some(Held::Hover) && !selected).then_some(p.hover)
}

/// How far a two-line row's mark drops below its words' top.
fn mark_drop(mark: StatusMark) -> f32 {
    match mark {
        StatusMark::Cells(_) => CELLS_DROP,
        StatusMark::Ring => RING_DROP,
    }
}

/// The keyboard ring: the accent, 2 px wide, inside the row's edge.
fn focus_inset(p: Palette) -> Vec<BoxShadow> {
    let color: Hsla = rgb(p.accent).into();
    vec![BoxShadow {
        color,
        offset: point(px(0.0), px(0.0)),
        blur_radius: px(0.0),
        spread_radius: px(tokens::focus::ROW_INSET),
        inset: true,
    }]
}

impl RenderOnce for SessionRow {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let p = self.palette;
        let two_lines = self.subtitle.is_some();
        let shown = row_mark(self.state);
        let second = secondary(p, self.selected);
        let mark_id = ElementId::NamedChild(Arc::new(self.id.clone()), "mark".into());
        let label = format!("{}, {}", self.title, status_word(self.state));
        // The 12 px ring runs a pixel past this 11 px slot, as the board draws it, so the words
        // stand where they stand beside the cells.
        let slot = div()
            .flex_none()
            .w(px(ROW.side()))
            .when(two_lines, |slot| slot.mt(px(mark_drop(shown))))
            .child(lead(mark_id, p, shown, self.reduce_motion));
        let body = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .child(div().truncate().child(self.title))
            .children(self.subtitle.map(|subtitle| {
                let style = tokens::text::CAPTION;
                div()
                    .truncate()
                    .text_size(px(style.size))
                    .line_height(px(style.line))
                    .text_color(rgb(second))
                    .child(subtitle)
            }));
        let meta = self.meta.map(|meta| {
            div()
                .flex_none()
                .text_size(px(tokens::text::CAPTION.size))
                .font_features(tabular())
                .text_color(rgb(second))
                .child(meta)
        });
        let style = tokens::text::ROW;
        let live = self.held.is_none();
        Button::new(self.id)
            .accessibility_label(label)
            .tab_stop(live)
            .w_full()
            .h(px(row_height(two_lines)))
            .flex_none()
            .justify_start()
            .gap(px(GAP))
            .px(px(tokens::space::ROW_PADDING_X))
            .rounded(px(tokens::radius::CONTROL))
            .text_size(px(style.size))
            .line_height(px(style.line))
            .text_color(rgb(p.text))
            .map(|row| {
                if two_lines {
                    row.items_start().pt(px(TWO_LINE_TOP))
                } else {
                    row.items_center()
                }
            })
            .when_some(held_fill(p, self.selected, self.held), |row, fill| {
                row.bg(rgb(fill))
            })
            .when(live && !self.selected, |row| {
                row.hover(move |s| s.bg(rgb(p.hover)))
            })
            .when(live, |row| {
                row.focus_visible(move |s| s.shadow(focus_inset(p)))
            })
            .when(self.held == Some(Held::Focus), |row| {
                row.shadow(focus_inset(p))
            })
            .when_some(self.on_click, |row, handler| {
                row.on_click(move |event, window, cx| handler(event, window, cx))
            })
            .child(slot)
            .child(body)
            .children(meta)
    }
}

/// Session rows one under another, with the selected row marked by a band behind them that
/// glides to it. The band settles at once when the system asks for less motion.
#[derive(IntoElement)]
pub struct SessionList {
    id: ElementId,
    palette: Palette,
    rows: Vec<SessionRow>,
    selected: Option<usize>,
}

impl SessionList {
    pub fn new(id: impl Into<ElementId>, palette: Palette, selected: Option<usize>) -> Self {
        Self {
            id: id.into(),
            palette,
            rows: Vec::new(),
            selected,
        }
    }

    pub fn row(mut self, row: SessionRow) -> Self {
        self.rows.push(row);
        self
    }
}

/// Where the selected row's top edge is: the rows above it and the gaps between them.
fn band_top(heights: &[f32], gap: f32, selected: usize) -> f32 {
    heights[..selected]
        .iter()
        .fold(0.0, |top, height| top + height + gap)
}

impl RenderOnce for SessionList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = self.palette;
        let gap = tokens::space::ROW_GAP;
        let heights: Vec<f32> = self.rows.iter().map(SessionRow::height).collect();
        let band = self
            .selected
            .filter(|&selected| selected < heights.len())
            .map(|selected| {
                let top = band_top(&heights, gap, selected);
                let top: f32 = spring((self.id.clone(), "band-top"), top, GLIDE, window, cx);
                let height: f32 = spring(
                    (self.id.clone(), "band-height"),
                    heights[selected],
                    GLIDE,
                    window,
                    cx,
                );
                band(p, top, height)
            });
        let selected = self.selected;
        let rows = self
            .rows
            .into_iter()
            .enumerate()
            .map(|(i, row)| SessionRow {
                selected: selected == Some(i),
                ..row
            });
        div()
            .relative()
            .flex()
            .flex_col()
            .gap(px(gap))
            .children(band)
            .children(rows)
    }
}

/// The selected row's fill, drawn behind the rows.
fn band(p: Palette, top: f32, height: f32) -> Div {
    div()
        .absolute()
        .left_0()
        .right_0()
        .top(px(top))
        .h(px(height))
        .rounded(px(tokens::radius::CONTROL))
        .bg(rgb(p.active))
}

#[cfg(test)]
mod tests {
    use ch_ui::{DARK, LIGHT, tokens};

    use super::{Held, band_top, held_fill, row_height, secondary};

    #[test]
    fn a_second_line_makes_the_boards_two_line_row() {
        assert_eq!(row_height(true), 44.0);
        assert_eq!(row_height(false), 32.0);
    }

    #[test]
    fn the_band_sits_under_the_rows_and_gaps_above_the_selected_row() {
        let heights = [44.0, 32.0, 44.0];
        assert_eq!(band_top(&heights, 2.0, 0), 0.0);
        assert_eq!(band_top(&heights, 2.0, 1), 46.0);
        assert_eq!(band_top(&heights, 2.0, 2), 80.0);
    }

    #[test]
    fn the_selected_rows_second_line_is_muted_and_the_rest_faint() {
        for p in [LIGHT, DARK] {
            assert_eq!(secondary(p, true), p.text_muted);
            assert_eq!(secondary(p, false), p.text_faint);
        }
    }

    #[test]
    fn only_a_held_hover_paints_a_fill_and_never_on_the_selected_row() {
        for p in [LIGHT, DARK] {
            assert_eq!(held_fill(p, false, Some(Held::Hover)), Some(p.hover));
            assert_eq!(held_fill(p, true, Some(Held::Hover)), None);
            assert_eq!(held_fill(p, false, Some(Held::Focus)), None);
            assert_eq!(held_fill(p, false, None), None);
        }
    }

    #[test]
    fn the_inset_ring_is_as_wide_as_the_ring_so_it_meets_the_rows_edge() {
        // An inset shadow starts at the edge, so it draws the board's outline, 2 px wide and
        // 2 px inside, only while the two are equal.
        const { assert!(tokens::focus::ROW_INSET == tokens::focus::RING) };
    }
}
