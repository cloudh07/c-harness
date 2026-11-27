//! The board's inspector: three tabs over the session's changes, its checks and its checkpoints.
//! The Changes tab leads with a line of totals, then one card per file with its counts and its
//! hunks, read from the patch the runner sent.
//!
//! The session screen and the gallery draw the tab bar, the totals and the cards from the same
//! functions, so the gallery's specimen is the app's own drawing.

use std::cell::RefCell;
use std::rc::Rc;

use ch_ui::Palette;
use ch_ui::tokens::{height, radius, text};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{Div, IntoElement, ParentElement, SharedString, Styled, div, px, rgb};

use crate::parts::tabular;
use crate::thread_rows::typed;
use crate::view_model::{DiffTotals, FileDiff, Line, LineKind, patch_files};
use crate::widgets::{MONO, muted};

/// The tabs, in the order the bar shows them.
pub const TAB_LABELS: [&str; 3] = ["Changes", "Checks", "Checkpoints"];
/// Under the cards when the runner sent only the start of a large patch.
pub const CUT_SHORT: &str = "The diff is cut short. The worktree has all of it.";
/// Cards the Changes tab shows; the files after them are counted under the last card.
const SHOWN_FILES: usize = 12;
/// Lines one card shows before it says how many more the full diff has.
const FILE_LINES: usize = 40;
/// Lines all the cards show together, so a large change does not lay out thousands of rows.
const TOTAL_LINES: usize = 200;

/// The tab bar's side padding.
const TABS_SIDE: f32 = 12.0;
const SUMMARY_TOP: f32 = 6.0;
const SUMMARY_SIDE: f32 = 14.0;
const SUMMARY_BOTTOM: f32 = 10.0;
/// Between the summary's words and its counts, and between a card's path and its counts.
const GAP: f32 = 8.0;
/// Each card's margin at the sides, which the notes under the cards line up with.
const CARD_SIDE: f32 = 12.0;
const CARD_BOTTOM: f32 = 10.0;
/// The side padding of a card's head and of each line in it.
const ROW_SIDE: f32 = 10.0;
const BODY_TOP: f32 = 4.0;
const BODY_BOTTOM: f32 = 6.0;
/// Between a card's two counts, as wide as the space the board leaves there.
const COUNT_GAP: f32 = 4.0;

/// Which pane the inspector shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Changes,
    Checks,
    Checkpoints,
}

impl Tab {
    /// The tab at `index` in [`TAB_LABELS`].
    pub fn at(index: usize) -> Option<Tab> {
        match index {
            0 => Some(Tab::Changes),
            1 => Some(Tab::Checks),
            2 => Some(Tab::Checkpoints),
            _ => None,
        }
    }
}

/// The files of the last patch read, so a frame does not read the same patch again.
#[derive(Default)]
pub struct Parsed(RefCell<Option<(String, Rc<[FileDiff]>)>>);

impl Parsed {
    pub fn files(&self, patch: &str) -> Rc<[FileDiff]> {
        let mut last = self.0.borrow_mut();
        if let Some((read, files)) = last.as_ref()
            && read == patch
        {
            return files.clone();
        }
        let files: Rc<[FileDiff]> = patch_files(patch).into();
        *last = Some((patch.to_string(), files.clone()));
        files
    }
}

/// The bar the tabs sit in, above the pane.
pub fn tab_bar(control: impl IntoElement) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .h(px(height::BAR))
        .px(px(TABS_SIDE))
        .child(control)
}

/// "1 file changed", "3 files changed".
fn files_changed(files: u32) -> String {
    if files == 1 {
        "1 file changed".to_string()
    } else {
        format!("{files} files changed")
    }
}

/// What the cards add up to, for a diff whose stat was cut before its last line.
pub fn totals_of(files: &[FileDiff]) -> DiffTotals {
    DiffTotals {
        files: u32::try_from(files.len()).unwrap_or(u32::MAX),
        insertions: files
            .iter()
            .fold(0, |sum: u32, file| sum.saturating_add(file.added)),
        deletions: files
            .iter()
            .fold(0, |sum: u32, file| sum.saturating_add(file.removed)),
    }
}

/// The Changes tab's diff: the totals, a card for each of the first files, and how many files
/// the cards leave out. `totals` comes from git's stat, so it counts files the patch lost to a
/// cut too.
pub fn changes(p: Palette, totals: DiffTotals, files: &[FileDiff]) -> Div {
    let budgets = line_budgets(files);
    let shown = budgets.len();
    let hidden = usize::try_from(totals.files)
        .unwrap_or(usize::MAX)
        .saturating_sub(shown);
    let cards = files
        .iter()
        .zip(budgets)
        .map(|(file, budget)| file_card(p, file, budget));
    div()
        .flex()
        .flex_col()
        .child(summary(p, totals))
        .children(cards)
        .children((hidden > 0).then(|| {
            note(
                p,
                format!(
                    "{hidden} more {} in the full diff.",
                    if hidden == 1 { "file" } else { "files" }
                ),
            )
        }))
}

/// A muted line under the cards, in line with their edges.
pub fn note(p: Palette, text: impl Into<SharedString>) -> Div {
    div()
        .px(px(CARD_SIDE))
        .pb(px(CARD_BOTTOM))
        .child(muted(p, text))
}

fn summary(p: Palette, totals: DiffTotals) -> Div {
    typed(div(), text::META)
        .flex()
        .items_center()
        .gap(px(GAP))
        .pt(px(SUMMARY_TOP))
        .px(px(SUMMARY_SIDE))
        .pb(px(SUMMARY_BOTTOM))
        .text_color(rgb(p.text_muted))
        .child(files_changed(totals.files))
        .child(count(p.success, format!("+{}", totals.insertions)))
        .child(count(p.danger, format!("−{}", totals.deletions)))
}

fn count(color: u32, text: String) -> Div {
    div()
        .font_features(tabular())
        .text_color(rgb(color))
        .child(text)
}

/// How many lines each of the first [`SHOWN_FILES`] cards may show: [`FILE_LINES`] each, until
/// the cards together reach [`TOTAL_LINES`].
fn line_budgets(files: &[FileDiff]) -> Vec<usize> {
    files
        .iter()
        .take(SHOWN_FILES)
        .scan(TOTAL_LINES, |left, file| {
            let budget = FILE_LINES.min(*left);
            *left -= budget.min(line_count(file));
            Some(budget)
        })
        .collect()
}

fn line_count(file: &FileDiff) -> usize {
    file.hunks.iter().map(|hunk| hunk.lines.len()).sum()
}

/// One row of a card's body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Row<'a> {
    /// A hunk's start, with the line it starts on.
    Hunk(u32),
    Line(&'a Line),
}

/// The rows a card shows within `budget` lines, and how many lines it leaves out. A hunk's
/// header shows only when one of its lines does.
fn card_rows(file: &FileDiff, budget: usize) -> (Vec<Row<'_>>, usize) {
    let mut rows = Vec::new();
    let mut shown = 0;
    let mut hidden = 0;
    for hunk in &file.hunks {
        let take = budget.saturating_sub(shown).min(hunk.lines.len());
        if take > 0 {
            rows.push(Row::Hunk(hunk.line));
            rows.extend(hunk.lines[..take].iter().map(Row::Line));
            shown += take;
        }
        hidden += hunk.lines.len() - take;
    }
    (rows, hidden)
}

/// A file's card: its path and counts, then its hunks within `budget` lines.
fn file_card(p: Palette, file: &FileDiff, budget: usize) -> Div {
    let (rows, hidden) = card_rows(file, budget);
    let counts = if file.binary {
        div().text_color(rgb(p.text_faint)).child("binary")
    } else {
        div()
            .flex()
            .gap(px(COUNT_GAP))
            .child(count(p.success, format!("+{}", file.added)))
            .child(count(p.danger, format!("−{}", file.removed)))
    };
    let head = typed(div(), text::META)
        .flex()
        .items_center()
        .gap(px(GAP))
        .h(px(height::FILE_ROW))
        .px(px(ROW_SIDE))
        .child(
            // The start of a long path goes first, so the file's name stays in view.
            typed(div(), text::MONO_SMALL)
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis_start()
                .font_family(MONO)
                .child(file.path.clone()),
        )
        .child(typed(counts, text::CAPTION).flex_none());
    let body = (!rows.is_empty()).then(|| {
        typed(div(), text::DIFF)
            .flex()
            .flex_col()
            .pt(px(BODY_TOP))
            .pb(px(BODY_BOTTOM))
            .border_t_1()
            .border_color(rgb(p.border))
            .font_family(MONO)
            .children(rows.into_iter().map(|row| diff_row(p, row)))
            .children((hidden > 0).then(|| {
                faint_row(p).child(format!(
                    "{hidden} more {} in the full diff.",
                    if hidden == 1 { "line" } else { "lines" }
                ))
            }))
    });
    div()
        .flex()
        .flex_col()
        .mx(px(CARD_SIDE))
        .mb(px(CARD_BOTTOM))
        .border_1()
        .border_color(rgb(p.border))
        .rounded(px(radius::CARD))
        .bg(rgb(p.elevated))
        .overflow_hidden()
        .child(head)
        .children(body)
}

fn faint_row(p: Palette) -> Div {
    div().px(px(ROW_SIDE)).text_color(rgb(p.text_faint))
}

fn diff_row(p: Palette, row: Row<'_>) -> Div {
    let line = match row {
        Row::Hunk(start) => return faint_row(p).child(format!("@@ line {start}")),
        Row::Line(line) => line,
    };
    let (sigil, background) = match line.kind {
        LineKind::Added => ('+', Some(p.add)),
        LineKind::Removed => ('-', Some(p.del)),
        LineKind::Context => (' ', None),
    };
    div()
        .px(px(ROW_SIDE))
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis()
        .when_some(background, |row, color| row.bg(rgb(color)))
        .child(format!("{sigil} {}", line.text))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fmt::Write as _;

    fn file(path: &str, hunks: &[usize]) -> FileDiff {
        let mut text = format!("diff --git a/{path} b/{path}\n--- a/{path}\n+++ b/{path}\n");
        for (i, lines) in hunks.iter().enumerate() {
            writeln!(text, "@@ -0,0 +{},{lines} @@", i * 100 + 1).unwrap();
            for n in 0..*lines {
                writeln!(text, "+line {n}").unwrap();
            }
        }
        patch_files(&text).remove(0)
    }

    #[test]
    fn tabs_follow_the_labels() {
        assert_eq!(Tab::at(0), Some(Tab::Changes));
        assert_eq!(Tab::at(1), Some(Tab::Checks));
        assert_eq!(Tab::at(2), Some(Tab::Checkpoints));
        assert_eq!(Tab::at(TAB_LABELS.len()), None);
        assert_eq!(Tab::default(), Tab::Changes);
    }

    #[test]
    fn files_changed_counts_one_and_many() {
        assert_eq!(files_changed(1), "1 file changed");
        assert_eq!(files_changed(0), "0 files changed");
        assert_eq!(files_changed(2), "2 files changed");
    }

    #[test]
    fn totals_add_up_the_cards() {
        let files = [file("a.rs", &[3]), file("b.rs", &[2, 1])];
        assert_eq!(
            totals_of(&files),
            DiffTotals {
                files: 2,
                insertions: 6,
                deletions: 0
            }
        );
        assert_eq!(
            totals_of(&[]),
            DiffTotals {
                files: 0,
                insertions: 0,
                deletions: 0
            }
        );
    }

    #[test]
    fn a_card_shows_each_hunk_under_its_header() {
        let f = file("a.rs", &[2, 1]);
        let (rows, hidden) = card_rows(&f, FILE_LINES);
        let heads: Vec<_> = rows
            .iter()
            .filter_map(|row| match row {
                Row::Hunk(line) => Some(*line),
                Row::Line(_) => None,
            })
            .collect();
        assert_eq!(heads, [1, 101]);
        assert_eq!(rows.len(), 5);
        assert!(matches!(rows[0], Row::Hunk(1)));
        assert!(matches!(rows[3], Row::Hunk(101)));
        assert_eq!(hidden, 0);
    }

    #[test]
    fn a_card_counts_the_lines_past_its_budget() {
        let f = file("a.rs", &[3, 4]);
        let (rows, hidden) = card_rows(&f, 3);
        // The first hunk fills the budget, so the second shows no header and no lines.
        assert_eq!(rows.len(), 4);
        assert!(!rows.contains(&Row::Hunk(101)));
        assert_eq!(hidden, 4);

        let (rows, hidden) = card_rows(&f, 5);
        assert_eq!(rows.len(), 1 + 3 + 1 + 2);
        assert_eq!(hidden, 2);
    }

    #[test]
    fn a_card_without_lines_has_no_rows() {
        let empty = file("a.rs", &[]);
        let (rows, hidden) = card_rows(&empty, FILE_LINES);
        assert_eq!(rows, []);
        assert_eq!(hidden, 0);
        let two = file("a.rs", &[2]);
        let (rows, hidden) = card_rows(&two, 0);
        assert_eq!(rows, []);
        assert_eq!(hidden, 2);
    }

    #[test]
    fn budgets_stop_at_the_shown_files_and_the_total() {
        let small: Vec<_> = (0..SHOWN_FILES + 3)
            .map(|i| file(&format!("f{i}.rs"), &[1]))
            .collect();
        let budgets = line_budgets(&small);
        assert_eq!(budgets.len(), SHOWN_FILES);
        assert!(budgets.iter().all(|budget| *budget == FILE_LINES));

        // Each large file spends its whole budget, so the total runs out on the sixth card.
        let large: Vec<_> = (0..8)
            .map(|i| file(&format!("f{i}.rs"), &[FILE_LINES * 2]))
            .collect();
        let budgets = line_budgets(&large);
        assert_eq!(
            budgets,
            [
                FILE_LINES, FILE_LINES, FILE_LINES, FILE_LINES, FILE_LINES, 0, 0, 0
            ]
        );
        assert_eq!(budgets.iter().sum::<usize>(), TOTAL_LINES);
    }

    #[test]
    fn budgets_carry_what_a_short_card_leaves() {
        let files = [file("a.rs", &[2]), file("b.rs", &[FILE_LINES * 10])];
        assert_eq!(line_budgets(&files), [FILE_LINES, FILE_LINES]);
        assert_eq!(line_budgets(&[]), Vec::<usize>::new());
    }

    #[test]
    fn the_same_patch_is_read_once() {
        let parsed = Parsed::default();
        let patch = "diff --git a/a.rs b/a.rs\n@@ -1 +1 @@\n-a\n+b\n";
        let first = parsed.files(patch);
        let again = parsed.files(patch);
        assert!(Rc::ptr_eq(&first, &again));
        assert_eq!(first.len(), 1);
        let other = parsed.files("diff --git a/b.rs b/b.rs\n");
        assert!(!Rc::ptr_eq(&first, &other));
        assert_eq!(other[0].path, "b.rs");
    }
}
