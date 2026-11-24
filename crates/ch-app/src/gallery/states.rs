//! The state page: the board's state matrix, one control per row held in each state, and a
//! segmented control that can be used, to see its thumb slide and its arrow keys.

use ch_ui::Palette;
use gpui_kit::{AnyView, Div, ParentElement, Stateful, Styled, div, px};

use super::{caption, side};
use crate::button_look::Shown;
use crate::seg;
use crate::widgets::eyebrow;

/// The board's gaps in the matrix: 14 px between lines when a row wraps, 24 px across.
const ROW_GAP: f32 = 14.0;
const COLUMN_GAP: f32 = 24.0;
/// Between a state's name and the control held in it.
const LABEL_GAP: f32 = 6.0;

/// The choices the board's matrix holds the segmented control on.
const SEG_LABELS: [&str; 2] = ["Changes", "Checks"];

pub(super) fn column(id: &'static str, p: Palette, live: AnyView) -> Stateful<Div> {
    side(id, p)
        .child(eyebrow(p, "Segmented control"))
        .child(matrix_row(p, |shown| {
            seg::specimen(p, shown.name(), &SEG_LABELS, shown)
        }))
        .child(eyebrow(p, "Segmented control, live"))
        .child(div().flex().child(live))
}

/// One control in every state, each under its name, wrapping as the board's matrix does.
fn matrix_row<E: gpui_kit::IntoElement>(p: Palette, held: impl Fn(Shown) -> E) -> Div {
    Shown::ALL.into_iter().fold(
        div()
            .flex()
            .flex_wrap()
            .items_end()
            .gap_x(px(COLUMN_GAP))
            .gap_y(px(ROW_GAP)),
        |row, shown| {
            row.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(LABEL_GAP))
                    .child(caption(p, shown.name()))
                    .child(held(shown)),
            )
        },
    )
}
