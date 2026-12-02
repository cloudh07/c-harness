//! A record of when one ring was laid out and where its clock stood, for the gallery only.
//!
//! Started with `--frame-trace=<path>`. Every layout of the traced ring notes the time and the
//! phase the ring was given. A summary and the steps are written to the path when the record
//! starts, every two seconds while the bench runs and when the gallery closes, so a bench that is
//! stopped from its terminal still leaves a record. Even steps rule the pacing out as the reason
//! a ring reads as stutter. Uneven steps point at it.
//!
//! The record is taken at layout. It cannot see when a frame reached the screen.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use ch_ui::ring::CYCLE_MS;

const FLAG_PREFIX: &str = "--frame-trace=";
/// How often a running bench writes its record.
pub(super) const SAVE_EVERY: Duration = Duration::from_secs(2);
/// Enough for five minutes at 60 layouts a second. Later layouts are not recorded.
const MAX_FRAMES: usize = 20_000;
/// The window's first seconds are busy with start-up and are left out of the summary.
const SETTLE_MS: f64 = 3000.0;
/// A step this many times the usual one is a layout that came late.
const LATE: f64 = 1.5;
/// How many late layouts are listed by their time.
const LISTED: usize = 20;
const OFF_A_TENTH: f64 = 0.10;
const OFF_A_QUARTER: f64 = 0.25;

/// One writer at a time, whichever record it is for. A write reads the record inside its turn, so
/// the file never goes back to an older record.
static WRITING: Mutex<()> = Mutex::new(());

/// One layout of the ring: when, in ms since the record began, at which phase of its cycle, and
/// how many times the bench had been drawn by then.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Frame {
    at_ms: f64,
    phase: f32,
    draws: u64,
}

struct Trace {
    started: Instant,
    frames: Vec<Frame>,
    draws: u64,
}

/// The record, shared by the ring that fills it and the gallery that writes it out.
#[derive(Clone)]
pub(super) struct Recorder(Arc<Mutex<Trace>>);

impl Recorder {
    pub(super) fn start() -> Self {
        Self(Arc::new(Mutex::new(Trace {
            started: Instant::now(),
            frames: Vec::new(),
            draws: 0,
        })))
    }

    /// Counts one draw of the bench and says how many there have been.
    pub(super) fn drawn(&self) -> u64 {
        let mut trace = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        trace.draws += 1;
        trace.draws
    }

    /// Notes one layout of the ring at `phase`.
    pub(super) fn note(&self, phase: f32) {
        let mut trace = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if trace.frames.len() < MAX_FRAMES {
            let at_ms = trace.started.elapsed().as_secs_f64() * 1000.0;
            let draws = trace.draws;
            trace.frames.push(Frame {
                at_ms,
                phase,
                draws,
            });
        }
    }

    /// Writes the summary to `path`, over what is there. Nothing waits on the outcome, so a
    /// failure can only be said on the console.
    ///
    /// The record is copied and let go before it is turned into text, so the ring that fills it
    /// never waits on the disk.
    pub(super) fn save(&self, path: &Path) {
        let _turn = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
        let frames = self
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .frames
            .clone();
        if let Err(err) = write_over(path, &report(&frames)) {
            eprintln!(
                "c-harness: could not write the frame trace to {}: {err}",
                path.display()
            );
        }
    }

    /// Writes the record to `path` now and again after every `every`, from a thread of its own,
    /// until the last copy of the recorder is gone.
    ///
    /// The bench is a console program in a debug build. Closing its terminal ends it before the
    /// window is seen to close, so a record written only then would be lost.
    pub(super) fn keep_saving(&self, path: PathBuf, every: Duration) -> io::Result<JoinHandle<()>> {
        let record = Arc::downgrade(&self.0);
        std::thread::Builder::new()
            .name("frame-trace".to_owned())
            .spawn(move || {
                while let Some(record) = record.upgrade() {
                    Self(record).save(&path);
                    std::thread::sleep(every);
                }
            })
    }
}

/// The file the command line asks the trace to be written to, if it asks for one.
pub(super) fn target(mut args: impl Iterator<Item = String>) -> Option<PathBuf> {
    args.find_map(|arg| arg.strip_prefix(FLAG_PREFIX).map(str::to_owned))
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
}

/// Puts `text` at `path` whole: written beside it first, then moved over what is there, so a
/// bench stopped in the middle of a write leaves the record before it.
pub(super) fn write_over(path: &Path, text: &str) -> io::Result<()> {
    let mut beside = path.as_os_str().to_owned();
    beside.push(".part");
    let beside = PathBuf::from(beside);
    std::fs::write(&beside, text)?;
    std::fs::rename(&beside, path)
}

/// How many layouts fall in the window's first seconds.
fn early(frames: &[Frame]) -> usize {
    frames.partition_point(|frame| frame.at_ms < SETTLE_MS)
}

/// The layouts after the window's first seconds.
fn settled(frames: &[Frame]) -> &[Frame] {
    &frames[early(frames)..]
}

/// How far the ring's clock moved from each layout to the next, in ms of its cycle.
fn clock_steps(frames: &[Frame]) -> Vec<f64> {
    let cycle_ms = Duration::from_millis(CYCLE_MS).as_secs_f64() * 1000.0;
    frames
        .windows(2)
        .map(|pair| f64::from((pair[1].phase - pair[0].phase).rem_euclid(1.0)) * cycle_ms)
        .collect()
}

/// The time from each layout to the next, in ms.
fn wall_steps(frames: &[Frame]) -> Vec<f64> {
    frames
        .windows(2)
        .map(|pair| pair[1].at_ms - pair[0].at_ms)
        .collect()
}

/// How even a run of steps is.
#[derive(Debug)]
struct Spread {
    /// The middle step: half are shorter, half longer.
    usual: f64,
    shortest: f64,
    longest: f64,
    /// A tenth of the steps are shorter than this.
    low: f64,
    /// A tenth of the steps are longer than this.
    high: f64,
    /// Steps more than a tenth away from the usual one.
    off_a_tenth: usize,
    /// Steps more than a quarter away from the usual one.
    off_a_quarter: usize,
    /// Steps at least [`LATE`] times the usual one.
    late: usize,
}

fn spread(steps: &[f64]) -> Option<Spread> {
    let mut sorted = steps.to_vec();
    sorted.sort_by(f64::total_cmp);
    let (shortest, longest) = (*sorted.first()?, *sorted.last()?);
    let tenth = |n: usize| sorted[(sorted.len() - 1) * n / 10];
    let usual = tenth(5);
    let off = |share: f64| {
        steps
            .iter()
            .filter(|step| (**step - usual).abs() > usual * share)
            .count()
    };
    Some(Spread {
        usual,
        shortest,
        longest,
        low: tenth(1),
        high: tenth(9),
        off_a_tenth: off(OFF_A_TENTH),
        off_a_quarter: off(OFF_A_QUARTER),
        late: steps.iter().filter(|step| **step >= usual * LATE).count(),
    })
}

/// The lines that sum up one run of steps under `title`.
fn block(title: &str, steps: &[f64]) -> Vec<String> {
    let Some(pace) = spread(steps) else {
        return vec![format!("{title}: nothing recorded."), String::new()];
    };
    vec![
        format!("{title}:"),
        format!(
            "  usual {:.2}, shortest {:.2}, longest {:.2}, eight in ten between {:.2} and {:.2}",
            pace.usual, pace.shortest, pace.longest, pace.low, pace.high
        ),
        format!(
            "  of {} steps: {} over 10% off the usual, {} over 25% off, {} at least {LATE}x the usual",
            steps.len(),
            pace.off_a_tenth,
            pace.off_a_quarter,
            pace.late
        ),
        String::new(),
    ]
}

/// What the window's first seconds held. The summary leaves them out, and a hitch there is the
/// window starting, not the ring.
fn start_up(frames: &[Frame]) -> String {
    let first_seconds = &frames[..early(frames)];
    let within = format!("Start-up, the first {:.0} s", SETTLE_MS / 1000.0);
    let Some(first) = first_seconds.first() else {
        return format!("{within}: no layouts.");
    };
    let longest = wall_steps(first_seconds).into_iter().fold(0.0, f64::max);
    format!(
        "{within}: first layout at {:.0} ms, longest gap between layouts {longest:.1} ms.",
        first.at_ms
    )
}

/// Whether the bench was drawn once from each layout to the next. Ring 4 moves one step a draw,
/// so anything else means it did not keep pace with the traced ring.
fn draws_between(frames: &[Frame]) -> String {
    let steps: Vec<u64> = frames
        .windows(2)
        .map(|pair| pair[1].draws.saturating_sub(pair[0].draws))
        .collect();
    let none = steps.iter().filter(|step| **step == 0).count();
    let many = steps.iter().filter(|step| **step > 1).count();
    if steps.is_empty() {
        "Draws of the bench between layouts: nothing recorded.".to_owned()
    } else if none + many == 0 {
        "Draws of the bench between layouts: one every time.".to_owned()
    } else {
        format!(
            "Draws of the bench between layouts: of {} steps, {none} had none and {many} had more than one.",
            steps.len()
        )
    }
}

/// When the layouts that came late happened, with the gap before each.
fn late_layouts(frames: &[Frame], wall: &[f64]) -> String {
    let Some(pace) = spread(wall) else {
        return "Late layouts: nothing recorded.".to_owned();
    };
    let late: Vec<String> = frames
        .iter()
        .skip(1)
        .zip(wall)
        .filter(|(_, step)| **step >= pace.usual * LATE)
        .take(LISTED)
        .map(|(frame, step)| format!("{:.2} s ({step:.1} ms)", frame.at_ms / 1000.0))
        .collect();
    if late.is_empty() {
        "Late layouts: none.".to_owned()
    } else {
        format!(
            "Late layouts, the first {LISTED} at most, in seconds since the start: {}",
            late.join(", ")
        )
    }
}

/// The whole record as text: the summary first, every step last.
fn report(frames: &[Frame]) -> String {
    let steady = settled(frames);
    let (clock, wall) = (clock_steps(steady), wall_steps(steady));
    let head = vec![
        "C-Harness gallery frame trace".to_owned(),
        "Ring traced: way 1 at 12 px.".to_owned(),
        format!("One cycle of the ring is {CYCLE_MS} ms. A step runs from one layout to the next."),
        format!(
            "Written again every {} s while the bench runs, and when it closes.",
            SAVE_EVERY.as_secs()
        ),
        format!(
            "Layouts recorded: {}. After the first {:.0} s: {}.",
            frames.len(),
            SETTLE_MS / 1000.0,
            steady.len()
        ),
        start_up(frames),
        String::new(),
    ];
    let steps: Vec<String> = clock.iter().map(|step| format!("{step:.1}")).collect();
    let tail = vec![
        draws_between(steady),
        late_layouts(steady, &wall),
        String::new(),
        "Every step of the ring's clock after the first seconds, ms:".to_owned(),
        steps.join(" "),
    ];
    [
        head,
        block("How far the ring's clock moved between layouts, ms", &clock),
        block("Time between layouts, ms", &wall),
        tail,
    ]
    .concat()
    .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLOSE: f64 = 1e-3;
    /// Short enough to keep the tests quick, long enough to tell two writes apart.
    const TICK: Duration = Duration::from_millis(10);
    const PATIENCE: Duration = Duration::from_secs(5);

    /// Layouts at these times and phases, the bench drawn once for each.
    fn frames(points: &[(f64, f32)]) -> Vec<Frame> {
        points
            .iter()
            .zip(1..)
            .map(|(&(at_ms, phase), draws)| Frame {
                at_ms,
                phase,
                draws,
            })
            .collect()
    }

    fn args(list: &[&str]) -> impl Iterator<Item = String> {
        let owned: Vec<String> = list.iter().map(|arg| (*arg).to_owned()).collect();
        owned.into_iter()
    }

    fn close(got: f64, want: f64) -> bool {
        (got - want).abs() < CLOSE
    }

    /// Waits until `done` holds, for a few seconds at most.
    fn soon(done: impl Fn() -> bool) -> bool {
        let until = Instant::now() + PATIENCE;
        while Instant::now() < until {
            if done() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        done()
    }

    fn holds(path: &Path, needle: &str) -> bool {
        std::fs::read_to_string(path).is_ok_and(|text| text.contains(needle))
    }

    #[test]
    fn the_trace_flag_names_the_file_to_write() {
        let got = target(args(&[
            "c-harness",
            "--gallery",
            "--frame-trace=out/trace.txt",
        ]));

        assert_eq!(got, Some(PathBuf::from("out/trace.txt")));
    }

    #[test]
    fn no_flag_or_an_empty_one_records_nothing() {
        assert_eq!(target(args(&["c-harness", "--gallery"])), None);
        assert_eq!(target(args(&["c-harness", "--frame-trace="])), None);
    }

    #[test]
    fn even_steps_have_no_spread() {
        let pace = spread(&[16.0; 8]).unwrap();

        assert!(
            close(pace.usual, 16.0) && close(pace.shortest, 16.0),
            "{pace:?}"
        );
        assert!(close(pace.longest, 16.0), "{pace:?}");
        assert_eq!((pace.off_a_tenth, pace.off_a_quarter, pace.late), (0, 0, 0));
    }

    #[test]
    fn uneven_steps_are_counted_by_how_far_off_they_are() {
        let steps = [16.0, 16.0, 16.0, 16.0, 16.0, 16.0, 16.0, 18.0, 21.0, 33.0];

        let pace = spread(&steps).unwrap();

        assert!(close(pace.usual, 16.0) && close(pace.low, 16.0), "{pace:?}");
        assert!(
            close(pace.high, 21.0) && close(pace.longest, 33.0),
            "{pace:?}"
        );
        // 18, 21 and 33 are over a tenth off; 21 and 33 over a quarter; only 33 is late.
        assert_eq!((pace.off_a_tenth, pace.off_a_quarter, pace.late), (3, 2, 1));
    }

    #[test]
    fn nothing_recorded_has_no_spread() {
        assert!(spread(&[]).is_none());
    }

    #[test]
    fn the_first_seconds_are_left_out() {
        let all = frames(&[(0.0, 0.0), (2999.0, 0.2), (3000.0, 0.25), (3016.0, 0.26)]);

        assert_eq!(settled(&all), &all[2..]);
    }

    #[test]
    fn a_step_across_the_end_of_a_cycle_is_counted_forward() {
        let steps = clock_steps(&frames(&[(0.0, 0.99), (48.0, 0.01), (72.0, 0.02)]));

        // Two hundredths of a 2400 ms cycle, then one.
        assert_eq!(steps.len(), 2);
        assert!(close(steps[0], 48.0) && close(steps[1], 24.0), "{steps:?}");
    }

    #[test]
    fn wall_steps_are_the_gaps_between_layouts() {
        let steps = wall_steps(&frames(&[(10.0, 0.0), (26.0, 0.1), (60.0, 0.2)]));

        assert_eq!(steps.len(), 2);
        assert!(close(steps[0], 16.0) && close(steps[1], 34.0), "{steps:?}");
    }

    #[test]
    fn the_report_counts_the_layouts_and_names_the_late_one() {
        // One layout at start-up, then one every 16 ms with a single 40 ms gap.
        let record = frames(&[
            (0.0, 0.0),
            (3000.0, 0.25),
            (3016.0, 0.2567),
            (3032.0, 0.2633),
            (3048.0, 0.27),
            (3088.0, 0.2867),
            (3104.0, 0.2933),
            (3120.0, 0.3),
        ]);

        let text = report(&record);

        assert!(
            text.contains("Layouts recorded: 8. After the first 3 s: 7."),
            "{text}"
        );
        assert!(
            text.contains("of 6 steps: 1 over 10% off the usual"),
            "{text}"
        );
        assert!(text.contains("3.09 s (40.0 ms)"), "{text}");
    }

    #[test]
    fn a_report_of_nothing_says_so() {
        let text = report(&[]);

        assert!(text.contains("Layouts recorded: 0."), "{text}");
        assert!(text.contains("nothing recorded"), "{text}");
    }

    #[test]
    fn the_report_says_what_the_first_seconds_held() {
        let record = frames(&[(400.0, 0.0), (500.0, 0.04), (2400.0, 0.9), (3000.0, 0.1)]);

        let text = report(&record);

        assert!(
            text.contains(
                "Start-up, the first 3 s: first layout at 400 ms, longest gap between layouts 1900.0 ms."
            ),
            "{text}"
        );
    }

    #[test]
    fn a_record_that_starts_late_has_no_start_up() {
        let line = start_up(&frames(&[(3000.0, 0.0), (3016.0, 0.01)]));

        assert_eq!(line, "Start-up, the first 3 s: no layouts.");
    }

    #[test]
    fn one_draw_for_every_layout_is_said_plainly() {
        let record = frames(&[(3000.0, 0.0), (3016.0, 0.01), (3032.0, 0.02)]);

        assert_eq!(
            draws_between(&record),
            "Draws of the bench between layouts: one every time."
        );
    }

    #[test]
    fn layouts_that_did_not_get_one_draw_each_are_counted() {
        // From one layout to the next the bench was drawn 0 times, once, then 3 times.
        let record: Vec<Frame> = [1, 1, 2, 5]
            .iter()
            .map(|&draws| Frame {
                at_ms: 0.0,
                phase: 0.0,
                draws,
            })
            .collect();

        assert_eq!(
            draws_between(&record),
            "Draws of the bench between layouts: of 3 steps, 1 had none and 1 had more than one."
        );
    }

    #[test]
    fn a_layout_is_stamped_with_the_draws_so_far() {
        let recorder = Recorder::start();

        recorder.note(0.0);
        let counted = (recorder.drawn(), recorder.clone().drawn());
        recorder.note(0.1);

        let stamps: Vec<u64> = recorder
            .0
            .lock()
            .unwrap()
            .frames
            .iter()
            .map(|frame| frame.draws)
            .collect();
        assert_eq!(counted, (1, 2));
        assert_eq!(stamps, [0, 2]);
    }

    #[test]
    fn a_recorder_writes_what_it_and_its_copies_noted() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("trace.txt");
        let recorder = Recorder::start();

        recorder.note(0.0);
        recorder.clone().note(0.5);
        recorder.save(&path);

        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("Layouts recorded: 2."), "{text}");
    }

    #[test]
    fn a_recorder_stops_at_its_limit() {
        let recorder = Recorder::start();

        for _ in 0..MAX_FRAMES + 5 {
            recorder.note(0.0);
        }

        assert_eq!(recorder.0.lock().unwrap().frames.len(), MAX_FRAMES);
    }

    #[test]
    fn a_record_takes_the_place_of_the_one_before_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("trace.txt");

        write_over(&path, "first").unwrap();
        write_over(&path, "second").unwrap();

        let left: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "second");
        assert_eq!(left, ["trace.txt"]);
    }

    #[test]
    fn a_record_with_nowhere_to_go_is_an_error() {
        let dir = tempfile::tempdir().unwrap();

        let outcome = write_over(&dir.path().join("missing").join("trace.txt"), "text");

        assert!(outcome.is_err());
    }

    #[test]
    fn a_running_bench_writes_its_record_without_being_closed() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("trace.txt");
        let recorder = Recorder::start();

        let saver = recorder.keep_saving(path.clone(), TICK).unwrap();

        assert!(
            soon(|| holds(&path, "Layouts recorded: 0.")),
            "nothing was written at the start"
        );
        recorder.note(0.0);
        recorder.note(0.1);
        assert!(
            soon(|| holds(&path, "Layouts recorded: 2.")),
            "the later layouts were not written"
        );
        drop(recorder);
        assert!(soon(|| saver.is_finished()));
    }

    #[test]
    fn the_writing_stops_when_the_last_recorder_is_gone() {
        let dir = tempfile::tempdir().unwrap();
        let recorder = Recorder::start();
        let copy = recorder.clone();
        let saver = recorder
            .keep_saving(dir.path().join("trace.txt"), TICK)
            .unwrap();

        drop(recorder);
        std::thread::sleep(TICK * 3);
        let went_on_with_a_copy = !saver.is_finished();
        drop(copy);

        assert!(
            went_on_with_a_copy,
            "the writing stopped while a copy was left"
        );
        assert!(
            soon(|| saver.is_finished()),
            "the writing went on with no recorder left"
        );
    }
}
