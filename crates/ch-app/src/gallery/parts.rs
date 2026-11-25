//! The small parts page: the board's skeleton, key caps, chips, context meters and callouts, then
//! the chip that marks what waits for the core, the board's sixteen icons and the small mark
//! beside the product name.

use ch_ui::Palette;
use ch_ui::cell_row::Risk;
use gpui_kit::{Div, ParentElement, Stateful, Styled, div, px};

use super::{caption, figure, inline, side, specs};
use crate::assets::{Icon, icon};
use crate::brand;
use crate::parts::{chip, core_chip, kbd, meter, risk_chip, skeleton};
use crate::widgets::{Callout, callout, eyebrow};

/// The board's figure widths for the skeleton and for a callout.
const SKELETON_WIDTH: f32 = 240.0;
const CALLOUT_WIDTH: f32 = 360.0;
/// The meters stand further apart than other inline parts, as the board sets them.
const METER_GAP_X: f32 = 24.0;
const METER_GAP_Y: f32 = 10.0;
/// An icon at the size the app draws one beside text, over its name.
const ICON_SIZE: f32 = 16.0;
const ICON_COLUMN: f32 = 56.0;
const ICON_NAME_GAP: f32 = 6.0;

/// The key caps the board shows.
const KEYS: [&str; 3] = ["Ctrl K", "Enter", "Esc"];
/// The shares of the context the board's meters show: low, high and nearly full.
const METERS: [u8; 3] = [38, 72, 86];
/// The board's callouts, in [`Callout::ALL`]'s order: the sentence, then the caption under it.
const CALLOUTS: [(&str, &str); 3] = [
    (
        "Prompts and file contents go to the model provider you chose. Nothing else leaves this \
         machine.",
        "Note",
    ),
    (
        "The working tree changed since this diff was made. Reload it before you review.",
        "Warning",
    ),
    (
        "The agent stopped: the provider refused the key. Check it in Settings, then send the \
         prompt again.",
        "Error: what happened, then what to do",
    ),
];

pub(super) fn column(id: &'static str, p: Palette) -> Stateful<Div> {
    side(id, p)
        .child(eyebrow(p, "Small parts"))
        .child(caption(
            p,
            "Key cap, chip, skeleton, meter and callout. Chips and callouts are neutral; level \
             cells or an icon carry the level, and the words name it.",
        ))
        .child(small_parts(p))
        .child(eyebrow(p, "Waits for the core"))
        .child(figure(
            p,
            core_chip(p),
            "Marks a state the session model cannot report yet",
        ))
        .child(eyebrow(p, "Icons"))
        .child(figure(
            p,
            icons(p),
            "The board's sixteen icons, drawn in the colour of the text beside them",
        ))
        .child(eyebrow(p, "Mark"))
        .child(figure(
            p,
            brand::lockup(p),
            "The small mark beside the product name, as the sidebar header draws it",
        ))
}

/// The board's small parts row, in its order.
fn small_parts(p: Palette) -> Div {
    let keys = KEYS
        .into_iter()
        .fold(inline(), |row, keys| row.child(kbd(p, keys)));
    let chips = Risk::ALL.into_iter().enumerate().fold(
        inline().child(chip(p, None, "Connected tool")),
        |row, (i, risk)| row.child(risk_chip(("risk", i), p, risk)),
    );
    let meters = METERS.into_iter().enumerate().fold(
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(px(METER_GAP_X))
            .gap_y(px(METER_GAP_Y)),
        |row, (i, percent)| row.child(meter(("meter", i), p, percent, None)),
    );
    let callouts =
        Callout::ALL
            .into_iter()
            .zip(CALLOUTS)
            .fold(specs(), |row, (kind, (text, name))| {
                row.child(figure(
                    p,
                    div().w(px(CALLOUT_WIDTH)).child(callout(p, kind, text)),
                    name,
                ))
            });
    specs()
        .child(figure(
            p,
            div().w(px(SKELETON_WIDTH)).child(skeleton(p)),
            "Skeleton: only where the shape is known, such as the session list at start-up",
        ))
        .child(figure(p, keys, "Key caps, in the interface font"))
        .child(figure(
            p,
            chips,
            "Chips: one to three level cells, and the level in words",
        ))
        .child(figure(
            p,
            meters,
            "Context meter: ten cells, one per tenth. From 80% it turns amber and says so.",
        ))
        .child(callouts)
}

/// Each of the board's icons over its name, muted, as the app draws them beside text.
fn icons(p: Palette) -> Div {
    Icon::BOARD.iter().fold(inline(), |row, &glyph| {
        row.child(
            div()
                .w(px(ICON_COLUMN))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(ICON_NAME_GAP))
                .child(icon(glyph, px(ICON_SIZE), p.text_muted))
                .child(caption(p, icon_name(glyph))),
        )
    })
}

/// The name the board gives an icon: its file name without the folder or the extension.
fn icon_name(glyph: Icon) -> &'static str {
    let path = glyph.path();
    let file = path.rsplit('/').next().unwrap_or(path);
    file.strip_suffix(".svg").unwrap_or(file)
}

#[cfg(test)]
mod tests {
    use super::icon_name;
    use crate::assets::Icon;

    #[test]
    fn each_board_icon_is_named_by_its_file_alone() {
        assert_eq!(icon_name(Icon::Check), "check");
        assert_eq!(icon_name(Icon::ChevronRight), "chev");
        for &glyph in Icon::BOARD {
            let name = icon_name(glyph);
            assert!(!name.is_empty(), "{glyph:?}");
            assert!(
                !name.contains('/') && !name.contains('.'),
                "{glyph:?}: {name}"
            );
        }
    }

    #[test]
    fn no_two_board_icons_share_a_name() {
        let mut names: Vec<_> = Icon::BOARD.iter().map(|&glyph| icon_name(glyph)).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), Icon::BOARD.len());
    }

    #[test]
    fn there_is_a_caption_for_each_kind_of_callout() {
        assert_eq!(super::CALLOUTS.len(), super::Callout::ALL.len());
    }
}
