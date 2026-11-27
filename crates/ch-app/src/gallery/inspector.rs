//! The inspector page: the board's panel, its tabs over the Changes tab, read from patches with
//! the parser the app uses, so the counts, the cards and the cuts are the app's own.

use ch_ui::Palette;
use ch_ui::tokens::layout;
use gpui_kit::{Div, IntoElement, ParentElement, Stateful, Styled, div, px, rgb};

use super::{figure, side};
use crate::button_look::Shown;
use crate::inspector::{self, CUT_SHORT, TAB_LABELS};
use crate::seg;
use crate::view_model::{DiffTotals, patch_files};
use crate::widgets::eyebrow;

/// The board's change: a hunk in the restore code and one in its tests, `+12 −4` and `+14 −5`.
const BOARD: &str = r#"diff --git a/crates/ch-app/src/driver/restore.rs b/crates/ch-app/src/driver/restore.rs
index 4c1e2a7..9b03d5f 100644
--- a/crates/ch-app/src/driver/restore.rs
+++ b/crates/ch-app/src/driver/restore.rs
@@ -88,10 +88,18 @@ impl Driver {
     /// Puts the worktree back to checkpoint `turn`. The tree it replaces is saved first.
     pub fn restore(&mut self, turn: u32) -> bool {
         let checkpoints_on = self.session.checkpoints_on();
-        if self.restoring {
-            return false;
-        }
-        self.send(Request::Restore { turn })
+        if self.restoring || !checkpoints_on {
+            return false;
+        }
+        if turn != 0 && self.session.checkpoint(turn).is_none() {
+            return false;
+        }
+        self.restoring = true;
+        let sent = self.send(Request::Restore { turn });
+        if !sent {
+            self.restoring = false;
+        }
+        sent
     }
     /// Whether a restore is waiting on the runner.
     pub fn restoring(&self) -> bool {
diff --git a/crates/ch-app/src/driver/tests.rs b/crates/ch-app/src/driver/tests.rs
index 70d4b18..e2a9c61 100644
--- a/crates/ch-app/src/driver/tests.rs
+++ b/crates/ch-app/src/driver/tests.rs
@@ -41,11 +41,20 @@ mod restore {
     #[test]
     fn restore_puts_the_tree_back() {
         let mut driver = driver_with_checkpoints(3);
-        assert!(driver.restore(2));
-        let sent = driver.sent();
-        assert_eq!(sent.len(), 1);
-        assert_eq!(sent[0], Request::Restore { turn: 2 });
-        assert!(driver.restoring());
+        assert!(driver.restore(2), "a saved checkpoint restores");
+        assert_eq!(driver.sent(), [Request::Restore { turn: 2 }]);
+        assert!(driver.restoring());
+        assert!(!driver.restore(1), "a second restore waits for the first");
+        assert_eq!(driver.sent().len(), 1);
+    }
+    #[test]
+    fn restore_refuses_a_turn_with_no_checkpoint() {
+        let mut driver = driver_with_checkpoints(3);
+        assert!(!driver.restore(7));
+        assert!(driver.sent().is_empty());
+        assert!(!driver.restoring());
+        assert!(driver.restore(0), "turn 0 is the session start");
+        assert_eq!(driver.sent().len(), 1);
     }
     #[test]
     fn restore_saves_the_tree_it_replaces() {
"#;

/// Lines in the new file of the cut change, more than one card shows.
const LONG: u32 = 50;
/// What git's stat counted for the cut change, files the cut patch lost included.
const CUT_TOTALS: DiffTotals = DiffTotals {
    files: 5,
    insertions: 118,
    deletions: 12,
};

/// A change whose patch git cut after two files: a new file longer than a card shows, and an
/// image, which has no lines.
fn cut_patch() -> String {
    let lines = (1..=LONG).fold(String::new(), |lines, n| {
        lines + "+    Step::new(" + &n.to_string() + ", \"send the queued prompt\"),\n"
    });
    format!(
        "diff --git a/crates/ch-core/src/queue.rs b/crates/ch-core/src/queue.rs\n\
         new file mode 100644\n\
         --- /dev/null\n\
         +++ b/crates/ch-core/src/queue.rs\n\
         @@ -0,0 +1,{LONG} @@\n\
         {lines}\
         diff --git a/docs/board.png b/docs/board.png\n\
         new file mode 100644\n\
         Binary files /dev/null and b/docs/board.png differ\n"
    )
}

/// The panel as the session shows it, with the tabs on Changes.
fn panel(p: Palette, tabs: &'static str, body: impl IntoElement) -> Div {
    div()
        .flex()
        .flex_col()
        .w(px(layout::INSPECTOR))
        .bg(rgb(p.surface))
        .border_1()
        .border_color(rgb(p.border))
        .child(inspector::tab_bar(seg::specimen(
            p,
            tabs,
            &TAB_LABELS,
            Shown::Default,
        )))
        .child(body)
}

pub(super) fn column(id: &'static str, p: Palette) -> Stateful<Div> {
    let board = patch_files(BOARD);
    let cut = patch_files(&cut_patch());
    side(id, p)
        .child(eyebrow(p, "Inspector"))
        .child(figure(
            p,
            panel(
                p,
                "tabs-board",
                inspector::changes(p, inspector::totals_of(&board), &board),
            ),
            "The board's change: the totals, then a card for each file with its hunks under \
             their first line. The cards show every line of a hunk, where the board shows a few",
        ))
        .child(figure(
            p,
            panel(
                p,
                "tabs-cut",
                inspector::changes(p, CUT_TOTALS, &cut).child(inspector::note(p, CUT_SHORT)),
            ),
            "A cut patch: git's stat counts five files and the patch stops after two. A card \
             stops at 40 lines and an image says it is binary",
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_board_change_reads_as_the_board_counts_it() {
        let files = patch_files(BOARD);
        assert_eq!(
            inspector::totals_of(&files),
            DiffTotals {
                files: 2,
                insertions: 26,
                deletions: 9
            }
        );
        let heads: Vec<(&str, u32, u32)> = files
            .iter()
            .map(|file| (file.path.as_str(), file.added, file.removed))
            .collect();
        assert_eq!(
            heads,
            [
                ("crates/ch-app/src/driver/restore.rs", 12, 4),
                ("crates/ch-app/src/driver/tests.rs", 14, 5)
            ]
        );
        let starts: Vec<u32> = files
            .iter()
            .flat_map(|file| file.hunks.iter().map(|hunk| hunk.line))
            .collect();
        assert_eq!(starts, [88, 41]);
    }

    #[test]
    fn the_cut_change_has_a_long_file_and_an_image() {
        let files = patch_files(&cut_patch());
        let heads: Vec<(&str, u32, bool)> = files
            .iter()
            .map(|file| (file.path.as_str(), file.added, file.binary))
            .collect();
        assert_eq!(
            heads,
            [
                ("crates/ch-core/src/queue.rs", LONG, false),
                ("docs/board.png", 0, true)
            ]
        );
        assert!(usize::try_from(CUT_TOTALS.files).unwrap() > files.len());
    }
}
