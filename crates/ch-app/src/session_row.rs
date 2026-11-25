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
    App, BoxShadow, ClickEvent, Div, ElementId, FontWeight, Hsla, InteractiveElement, IntoElement,
    ParentElement, RenderOnce, SharedString, StatefulInteractiveElement, Styled, Window, div,
    point, px, rgb,
};

use crate::parts::{lead, tabular};
use crate::view_model::{StatusMark, row_mark, status_word};
use crate::widgets::tip;

/// The board's space between a row's mark and its words.
const GAP: f32 = 8.0;
/// A two-line row starts its words this far below its top edge.
const TWO_LINE_TOP: f32 = 6.0;
/// How far a two-line row's mark sits below its words' top, so it centres on the title's line:
/// three pixels for the 11 px cells, two for the 12 px ring.
const CELLS_DROP: f32 = 3.0;
const RING_DROP: f32 = 2.0;
/// A group name's space above and below its 16 px line, and so its height.
const GROUP_TOP: f32 = 12.0;
const GROUP_BOTTOM: f32 = 4.0;
const GROUP_HEIGHT: f32 = GROUP_TOP + tokens::text::CAPTION.line + GROUP_BOTTOM;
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
    tooltip: Option<SharedString>,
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
            tooltip: None,
            on_click: None,
        }
    }

    /// Words shown while the pointer rests on the row.
    pub fn tooltip(mut self, text: impl Into<SharedString>) -> Self {
        self.tooltip = Some(text.into());
        self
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
pub fn focus_inset(p: Palette) -> Vec<BoxShadow> {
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
            .when_some(self.tooltip.filter(|_| live), |row, text| {
                row.tooltip(tip(p, text))
            })
            .when_some(self.on_click, |row, handler| {
                row.on_click(move |event, window, cx| handler(event, window, cx))
            })
            .child(slot)
            .child(body)
            .children(meta)
    }
}

/// What a list holds: a group's name over its rows, or a row.
enum Item {
    Group { label: SharedString, count: usize },
    // Boxed: a row carries its click handler and tooltip, far larger than a group name.
    Row(Box<SessionRow>),
}

impl Item {
    fn height(&self) -> f32 {
        match self {
            Item::Group { .. } => GROUP_HEIGHT,
            Item::Row(row) => row.height(),
        }
    }
}

/// Session rows one under another, with the selected row marked by a band behind them that
/// glides to it. The band settles at once when the system asks for less motion. Rows can sit
/// under group names, which the band passes over.
#[derive(IntoElement)]
pub struct SessionList {
    id: ElementId,
    palette: Palette,
    items: Vec<Item>,
    /// Counts rows only, not group names.
    selected: Option<usize>,
}

impl SessionList {
    pub fn new(id: impl Into<ElementId>, palette: Palette, selected: Option<usize>) -> Self {
        Self {
            id: id.into(),
            palette,
            items: Vec::new(),
            selected,
        }
    }

    pub fn row(mut self, row: SessionRow) -> Self {
        self.items.push(Item::Row(Box::new(row)));
        self
    }

    /// A group's name and how many sessions it holds, over the rows added after it.
    pub fn group(mut self, label: impl Into<SharedString>, count: usize) -> Self {
        self.items.push(Item::Group {
            label: label.into(),
            count,
        });
        self
    }
}

/// Where the selected item's top edge is: the items above it and the gaps between them.
fn band_top(heights: &[f32], gap: f32, selected: usize) -> f32 {
    heights[..selected]
        .iter()
        .fold(0.0, |top, height| top + height + gap)
}

/// Which item the `selected`-th row is, with group names counted in.
fn row_item(is_row: &[bool], selected: usize) -> Option<usize> {
    is_row
        .iter()
        .enumerate()
        .filter(|(_, row)| **row)
        .nth(selected)
        .map(|(item, _)| item)
}

impl RenderOnce for SessionList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = self.palette;
        let gap = tokens::space::ROW_GAP;
        let heights: Vec<f32> = self.items.iter().map(Item::height).collect();
        let is_row: Vec<bool> = self
            .items
            .iter()
            .map(|item| matches!(item, Item::Row(_)))
            .collect();
        let band = self
            .selected
            .and_then(|selected| row_item(&is_row, selected))
            .map(|item| {
                let top = band_top(&heights, gap, item);
                let top: f32 = spring((self.id.clone(), "band-top"), top, GLIDE, window, cx);
                let height: f32 = spring(
                    (self.id.clone(), "band-height"),
                    heights[item],
                    GLIDE,
                    window,
                    cx,
                );
                band(p, top, height)
            });
        let selected = self.selected;
        let mut rows_seen = 0;
        let items = self.items.into_iter().map(|item| match item {
            Item::Group { label, count } => group_name(p, label, count).into_any_element(),
            Item::Row(row) => {
                let this = rows_seen;
                rows_seen += 1;
                SessionRow {
                    selected: selected == Some(this),
                    ..*row
                }
                .into_any_element()
            }
        });
        div()
            .relative()
            .flex()
            .flex_col()
            .gap(px(gap))
            .children(band)
            .children(items)
    }
}

/// A group's name on the left and its count on the right, faint, over its rows.
fn group_name(p: Palette, label: SharedString, count: usize) -> Div {
    let style = tokens::text::CAPTION;
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_between()
        .h(px(GROUP_HEIGHT))
        .pt(px(GROUP_TOP))
        .pb(px(GROUP_BOTTOM))
        .px(px(tokens::space::ROW_PADDING_X))
        .text_size(px(style.size))
        .line_height(px(style.line))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(p.text_faint))
        .child(label)
        .child(div().font_features(tabular()).child(count.to_string()))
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

    use super::{GROUP_HEIGHT, Held, band_top, held_fill, row_height, row_item, secondary};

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
    fn a_group_name_is_as_tall_as_a_one_line_row() {
        // 12 above, the 16 px caption line, 4 below, as the board pads `.grp`.
        assert_eq!(GROUP_HEIGHT, 32.0);
    }

    #[test]
    fn the_band_passes_over_group_names_to_the_selected_row() {
        // Needs you, its row, Running, its row: the second row is the fourth item.
        let is_row = [false, true, false, true];
        assert_eq!(row_item(&is_row, 0), Some(1));
        assert_eq!(row_item(&is_row, 1), Some(3));
        assert_eq!(row_item(&is_row, 2), None);
        let heights = [GROUP_HEIGHT, 44.0, GROUP_HEIGHT, 44.0];
        assert_eq!(band_top(&heights, 2.0, 3), 114.0);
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
