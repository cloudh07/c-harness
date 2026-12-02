//! The tour, for capturing a page taller than the window without touching it.
//!
//! Started with `--gallery-tour=<path>`. Both columns of the page scroll down a window at a time
//! and hold each stop for [`HOLD`]. Each stop is written to `path` as it is reached: its number,
//! how far down it is and how far down the page goes, then `done` once the longer column has
//! reached its end. A capture script reads the file to know when to take its shots and that the
//! whole page was shown. The gallery stays open on the last stop.

use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui_kit::{Context, ScrollHandle, Task, point, px};

use super::trace::write_over;

const FLAG_PREFIX: &str = "--gallery-tour=";
/// How long each stop is held: long enough for a draw and two shots about 700 ms apart.
const HOLD: Duration = Duration::from_millis(2200);
/// How much of one stop the next shows again, so nothing falls between two shots.
const OVERLAP: f32 = 48.0;
/// Closer to the end than this, a column has reached it.
const AT_END: f32 = 0.5;
/// What the file says once the last stop has been shown.
const DONE: &str = "done\n";

/// The file the command line asks the tour to report to, if it asks for a tour.
pub(super) fn target(mut args: impl Iterator<Item = String>) -> Option<PathBuf> {
    args.find_map(|arg| arg.strip_prefix(FLAG_PREFIX).map(str::to_owned))
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
}

/// How far down the next stop is, a `step` below `y`, or `None` when `y` is already the end.
fn next_stop(y: f32, max: f32, step: f32) -> Option<f32> {
    (y < max - AT_END).then(|| (y + step).min(max))
}

/// The line for stop `stop`, `y` px down a page that scrolls `max` px.
fn stop_line(stop: u32, y: f32, max: f32) -> String {
    format!("stop {stop} y {y:.0} max {max:.0}\n")
}

/// The farthest either column goes: how far down it is now, and how far it can go.
fn reach(columns: &[ScrollHandle; 2]) -> (f32, f32) {
    columns.iter().fold((0.0, 0.0), |(y, max), column| {
        (
            // `0 - offset` and not `-offset`: at the top the offset is 0, and `-0.0` prints `-0`.
            y.max(0.0 - f32::from(column.offset().y)),
            max.max(f32::from(column.max_offset().y)),
        )
    })
}

/// Where the tour is. Stop 0 is before the page has been drawn.
struct Tour {
    path: PathBuf,
    stop: u32,
}

impl Tour {
    /// Takes the tour a stop on and writes it down. The first call marks the top of the page,
    /// once it has been drawn and its length is known; each later one moves both columns a
    /// window down. False once the last stop has been shown.
    fn tick(&mut self, columns: &[ScrollHandle; 2]) -> (bool, io::Result<()>) {
        let (y, max) = reach(columns);
        if self.stop == 0 {
            self.stop = 1;
            return (true, write_over(&self.path, &stop_line(self.stop, y, max)));
        }
        let view = f32::from(columns[0].bounds().size.height);
        let Some(next) = next_stop(y, max, (view - OVERLAP).max(OVERLAP)) else {
            return (false, write_over(&self.path, DONE));
        };
        for column in columns {
            column.set_offset(point(px(0.0), px(-next)));
        }
        self.stop += 1;
        (
            true,
            write_over(&self.path, &stop_line(self.stop, next, max)),
        )
    }
}

/// Runs the tour over `columns` in the view `cx` belongs to, redrawing it at every stop.
pub(super) fn run<V: 'static>(
    path: PathBuf,
    columns: [ScrollHandle; 2],
    cx: &mut Context<V>,
) -> Task<()> {
    let mut tour = Tour { path, stop: 0 };
    cx.spawn(async move |this, cx| {
        loop {
            cx.background_executor().timer(HOLD).await;
            let going = this.update(cx, |_, cx| {
                let (going, written) = tour.tick(&columns);
                report(&tour.path, written);
                cx.notify();
                going
            });
            if !matches!(going, Ok(true)) {
                break;
            }
        }
    })
}

fn report(path: &Path, written: io::Result<()>) {
    if let Err(err) = written {
        eprintln!(
            "c-harness: could not write the tour to {}: {err}",
            path.display()
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> impl Iterator<Item = String> {
        list.iter()
            .map(|arg| (*arg).to_owned())
            .collect::<Vec<_>>()
            .into_iter()
    }

    #[test]
    fn the_tour_is_asked_for_with_a_path() {
        assert_eq!(
            target(args(&[
                "c-harness",
                "--gallery",
                "--gallery-tour=out/tour.txt"
            ])),
            Some(PathBuf::from("out/tour.txt"))
        );
        assert_eq!(target(args(&["c-harness", "--gallery"])), None);
        assert_eq!(target(args(&["c-harness", "--gallery-tour="])), None);
    }

    #[test]
    fn each_stop_is_a_step_down_until_the_end() {
        assert_eq!(next_stop(0.0, 1500.0, 640.0), Some(640.0));
        assert_eq!(next_stop(640.0, 1500.0, 640.0), Some(1280.0));
        assert_eq!(
            next_stop(1280.0, 1500.0, 640.0),
            Some(1500.0),
            "the last stop is the end"
        );
        assert_eq!(next_stop(1500.0, 1500.0, 640.0), None);
        assert_eq!(
            next_stop(1499.7, 1500.0, 640.0),
            None,
            "a fraction short is the end"
        );
    }

    #[test]
    fn a_page_that_fits_the_window_has_no_stop_but_the_top() {
        assert_eq!(next_stop(0.0, 0.0, 640.0), None);
    }

    #[test]
    fn a_stop_line_names_the_stop_and_how_far_down_it_is() {
        assert_eq!(stop_line(2, 640.4, 1500.0), "stop 2 y 640 max 1500\n");
    }

    #[test]
    fn a_tour_over_a_page_that_fits_marks_the_top_then_is_done() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tour.txt");
        let columns = [ScrollHandle::new(), ScrollHandle::new()];
        let mut tour = Tour {
            path: path.clone(),
            stop: 0,
        };

        let (going, written) = tour.tick(&columns);
        written.unwrap();
        assert!(going);
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "stop 1 y 0 max 0\n"
        );

        let (going, written) = tour.tick(&columns);
        written.unwrap();
        assert!(!going);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), DONE);
    }

    #[test]
    fn the_farthest_column_sets_where_the_tour_is() {
        let columns = [ScrollHandle::new(), ScrollHandle::new()];
        columns[1].set_offset(point(px(0.0), px(-300.0)));
        assert_eq!(reach(&columns), (300.0, 0.0));
    }
}
