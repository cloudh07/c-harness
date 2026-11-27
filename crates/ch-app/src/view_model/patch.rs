//! The inspector's file cards, read from the patch the runner sends: one card per file with its
//! counts and its hunks.
//!
//! The runner runs a plain `git diff`, so the person's git config can change the path prefixes
//! (`diff.noprefix`, `diff.mnemonicPrefix`) and rename detection is on. The patch can also be cut
//! anywhere, mid-hunk or mid-line, once it passes the runner's budget. Nothing here trusts a
//! count or a prefix: a hunk that ends early just ends, and a header this reader cannot split
//! keeps its raw text.

/// What one line in a hunk is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    Added,
    Removed,
    Context,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub kind: LineKind,
    /// The line without its `+`, `-` or space, tabs as spaces, cut to [`LINE_CHARS`].
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hunk {
    /// Where the hunk starts in the new file, or in the old one for a file the change deletes.
    pub line: u32,
    pub lines: Vec<Line>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileDiff {
    pub path: String,
    pub added: u32,
    pub removed: u32,
    pub hunks: Vec<Hunk>,
    /// Git said the file is binary, so it has no lines.
    pub binary: bool,
}

/// A diff line longer than this shows its start; the card cuts it to its width anyway.
pub const LINE_CHARS: usize = 200;
/// Spaces a tab in a diff line takes.
const TAB: &str = "    ";

/// Every file the patch holds, in its order.
pub fn files(patch: &str) -> Vec<FileDiff> {
    let mut reader = Reader::default();
    for line in patch.lines() {
        reader.read(line);
    }
    reader.finish()
}

/// Lines a hunk still has to read, by the counts its header gave.
#[derive(Default)]
struct Left {
    old: u32,
    new: u32,
}

#[derive(Default)]
struct Reader {
    done: Vec<FileDiff>,
    file: Option<FileDiff>,
    left: Left,
}

impl Reader {
    fn read(&mut self, line: &str) {
        if let Some(header) = line.strip_prefix("diff --git ") {
            self.start_file(header);
            return;
        }
        let Some(file) = self.file.as_mut() else {
            return;
        };
        if self.left.old > 0 || self.left.new > 0 {
            hunk_line(file, &mut self.left, line);
            return;
        }
        if let Some(header) = line.strip_prefix("@@ ") {
            if let Some((hunk, left)) = hunk_start(header) {
                file.hunks.push(hunk);
                self.left = left;
            }
        } else if let Some(to) = line
            .strip_prefix("rename to ")
            .or_else(|| line.strip_prefix("copy to "))
        {
            file.path = unquote(to);
        } else if line.starts_with("Binary files ") {
            file.binary = true;
        }
    }

    fn start_file(&mut self, header: &str) {
        self.done.extend(self.file.take());
        self.left = Left::default();
        self.file = Some(FileDiff {
            path: header_path(header),
            added: 0,
            removed: 0,
            hunks: Vec::new(),
            binary: false,
        });
    }

    fn finish(mut self) -> Vec<FileDiff> {
        self.done.extend(self.file.take());
        self.done
    }
}

fn hunk_line(file: &mut FileDiff, left: &mut Left, line: &str) {
    let (kind, rest) = match line.split_at_checked(1) {
        Some(("+", rest)) => (LineKind::Added, rest),
        Some(("-", rest)) => (LineKind::Removed, rest),
        Some((" ", rest)) => (LineKind::Context, rest),
        // Git marks a last line with no newline after it; it is no line of the file.
        Some(("\\", _)) => return,
        // Some tools drop the space before an empty context line.
        None => (LineKind::Context, ""),
        Some(_) => {
            // Not a hunk line: the counts were wrong or the patch was cut. The hunk ends here.
            *left = Left::default();
            return;
        }
    };
    match kind {
        LineKind::Added => {
            file.added += 1;
            left.new = left.new.saturating_sub(1);
        }
        LineKind::Removed => {
            file.removed += 1;
            left.old = left.old.saturating_sub(1);
        }
        LineKind::Context => {
            left.old = left.old.saturating_sub(1);
            left.new = left.new.saturating_sub(1);
        }
    }
    if let Some(hunk) = file.hunks.last_mut() {
        hunk.lines.push(Line {
            kind,
            text: shown(rest),
        });
    }
}

/// The hunk a `@@ -a,b +c,d @@` header opens, and the lines it promises.
fn hunk_start(header: &str) -> Option<(Hunk, Left)> {
    let mut fields = header.split(' ');
    let (old_start, old) = range(fields.next()?.strip_prefix('-')?)?;
    let (new_start, new) = range(fields.next()?.strip_prefix('+')?)?;
    let line = if new_start == 0 { old_start } else { new_start };
    let hunk = Hunk {
        line,
        lines: Vec::new(),
    };
    Some((hunk, Left { old, new }))
}

/// `start,count`, where a missing count means one line.
fn range(text: &str) -> Option<(u32, u32)> {
    match text.split_once(',') {
        Some((start, count)) => Some((start.parse().ok()?, count.parse().ok()?)),
        None => Some((text.parse().ok()?, 1)),
    }
}

fn shown(text: &str) -> String {
    let text = text.strip_suffix('\r').unwrap_or(text).replace('\t', TAB);
    match text.char_indices().nth(LINE_CHARS) {
        Some((end, _)) => text[..end].to_owned(),
        None => text,
    }
}

/// The path a `diff --git <old> <new>` header names. Both sides carry the same path behind
/// their own prefix unless the file moved, and a moved file names its path again on a
/// `rename to` line, so the path is what the two sides share.
fn header_path(header: &str) -> String {
    let sides = if header.starts_with('"') {
        quoted_pair(header)
    } else {
        halves(header)
    };
    let Some((old, new)) = sides else {
        return header.to_owned();
    };
    if old == new {
        return new;
    }
    let shared = old
        .chars()
        .rev()
        .zip(new.chars().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let tail: String = new.chars().skip(new.chars().count() - shared).collect();
    match tail.strip_prefix('/') {
        Some(path) if !path.is_empty() => path.to_owned(),
        _ => new,
    }
}

/// An unquoted header splits in the middle when both sides are as long, as they are when the
/// file did not move and the prefixes are the same length.
fn halves(header: &str) -> Option<(String, String)> {
    let middle = header.len() / 2;
    let (old, rest) = header.split_at_checked(middle)?;
    let new = rest.strip_prefix(' ')?;
    (old.len() == new.len()).then(|| (old.to_owned(), new.to_owned()))
}

/// Two quoted sides, as git writes paths that hold unusual bytes.
fn quoted_pair(header: &str) -> Option<(String, String)> {
    let (old, rest) = quoted(header)?;
    let rest = rest.strip_prefix(' ')?;
    let (new, rest) = if rest.starts_with('"') {
        quoted(rest)?
    } else {
        (rest.to_owned(), "")
    };
    rest.is_empty().then_some((old, new))
}

/// A path as git prints it: plain, or in quotes with C escapes.
fn unquote(text: &str) -> String {
    match quoted(text) {
        Some((path, "")) => path,
        _ => text.to_owned(),
    }
}

/// The quoted string `text` starts with, unescaped, and what follows it.
fn quoted(text: &str) -> Option<(String, &str)> {
    let body = text.strip_prefix('"')?;
    let mut bytes = Vec::new();
    let mut chars = body.char_indices();
    while let Some((at, c)) = chars.next() {
        match c {
            '"' => {
                return Some((
                    String::from_utf8_lossy(&bytes).into_owned(),
                    &body[at + 1..],
                ));
            }
            '\\' => bytes.push(escape(&mut chars)?),
            other => {
                let mut buffer = [0; 4];
                bytes.extend_from_slice(other.encode_utf8(&mut buffer).as_bytes());
            }
        }
    }
    None
}

fn escape(chars: &mut std::str::CharIndices<'_>) -> Option<u8> {
    let (_, c) = chars.next()?;
    let byte = match c {
        'n' => b'\n',
        't' => b'\t',
        'r' => b'\r',
        'a' => 0x07,
        'b' => 0x08,
        'f' => 0x0c,
        'v' => 0x0b,
        '0'..='7' => {
            let mut value = c.to_digit(8)?;
            for _ in 0..2 {
                let (_, digit) = chars.next()?;
                value = value * 8 + digit.to_digit(8)?;
            }
            u8::try_from(value).ok()?
        }
        other => u8::try_from(u32::from(other)).ok()?,
    };
    Some(byte)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(hunk: &Hunk) -> Vec<LineKind> {
        hunk.lines.iter().map(|line| line.kind).collect()
    }

    #[test]
    fn a_file_reads_with_its_counts_and_hunks() {
        let patch = "diff --git a/src/a.rs b/src/a.rs\n\
                     index 1111111..2222222 100644\n\
                     --- a/src/a.rs\n\
                     +++ b/src/a.rs\n\
                     @@ -10,3 +10,4 @@ fn main() {\n \
                      keep\n\
                     -old\n\
                     +new\n\
                     +more\n \
                      end\n";
        let files = files(patch);
        assert_eq!(files.len(), 1);
        let file = &files[0];
        assert_eq!(file.path, "src/a.rs");
        assert_eq!((file.added, file.removed), (2, 1));
        assert_eq!(file.hunks.len(), 1);
        assert_eq!(file.hunks[0].line, 10);
        assert_eq!(
            kinds(&file.hunks[0]),
            [
                LineKind::Context,
                LineKind::Removed,
                LineKind::Added,
                LineKind::Added,
                LineKind::Context
            ]
        );
        assert_eq!(file.hunks[0].lines[1].text, "old");
    }

    #[test]
    fn content_that_looks_like_a_header_stays_content() {
        // A removed line "-- x" prints as "--- x" and an added "++ y" as "+++ y".
        let patch = "diff --git a/a b/a\n\
                     --- a/a\n\
                     +++ b/a\n\
                     @@ -1,2 +1,2 @@\n\
                     --- x\n\
                     +++ y\n \
                      z\n";
        let file = &files(patch)[0];
        assert_eq!((file.added, file.removed), (1, 1));
        assert_eq!(file.hunks[0].lines[0].text, "-- x");
        assert_eq!(file.hunks[0].lines[1].text, "++ y");
        assert_eq!(file.path, "a");
    }

    #[test]
    fn a_missing_count_means_one_line() {
        let patch = "diff --git a/a b/a\n@@ -1 +1 @@\n-x\n+y\ndiff --git a/b b/b\n";
        let files = files(patch);
        assert_eq!(files.len(), 2);
        assert_eq!((files[0].added, files[0].removed), (1, 1));
        assert_eq!(files[1].path, "b");
    }

    #[test]
    fn a_cut_patch_ends_cleanly() {
        let patch = "diff --git a/a b/a\n@@ -1,40 +1,40 @@\n x\n-y\n+z\n+half a li";
        let file = &files(patch)[0];
        assert_eq!((file.added, file.removed), (2, 1));
        assert_eq!(
            file.hunks[0].lines.last().map(|l| l.text.as_str()),
            Some("half a li")
        );
        assert!(
            files("diff --git a/a b/a\n@@ -1,")
                .iter()
                .all(|f| f.hunks.is_empty())
        );
        assert_eq!(files(""), []);
        assert!(
            files("@@ -1 +1 @@\n+x\n").is_empty(),
            "no file header, no card"
        );
    }

    #[test]
    fn a_bare_empty_line_in_a_hunk_is_context() {
        let patch = "diff --git a/a b/a\n@@ -1,3 +1,3 @@\n x\n\n-y\n+z\n";
        let file = &files(patch)[0];
        assert_eq!(
            kinds(&file.hunks[0]),
            [
                LineKind::Context,
                LineKind::Context,
                LineKind::Removed,
                LineKind::Added
            ]
        );
    }

    #[test]
    fn no_newline_marks_are_not_lines() {
        let patch = "diff --git a/a b/a\n@@ -1 +1 @@\n-x\n\\ No newline at end of file\n+y\n";
        let file = &files(patch)[0];
        assert_eq!((file.added, file.removed), (1, 1));
        assert_eq!(file.hunks[0].lines.len(), 2);
    }

    #[test]
    fn a_new_and_a_deleted_file_start_where_their_lines_are() {
        let patch = "diff --git a/n b/n\nnew file mode 100644\n--- /dev/null\n+++ b/n\n\
                     @@ -0,0 +1,2 @@\n+a\n+b\n\
                     diff --git a/d b/d\ndeleted file mode 100644\n--- a/d\n+++ /dev/null\n\
                     @@ -1,2 +0,0 @@\n-a\n-b\n";
        let files = files(patch);
        assert_eq!(files[0].path, "n");
        assert_eq!(files[0].hunks[0].line, 1);
        assert_eq!(files[1].path, "d");
        assert_eq!(files[1].hunks[0].line, 1);
        assert_eq!((files[1].added, files[1].removed), (0, 2));
    }

    #[test]
    fn prefixes_from_git_config_are_dropped() {
        let path = |patch: &str| files(patch)[0].path.clone();
        assert_eq!(
            path("diff --git c/src/x.rs w/src/x.rs\n"),
            "src/x.rs",
            "mnemonic"
        );
        assert_eq!(
            path("diff --git src/x.rs src/x.rs\n"),
            "src/x.rs",
            "no prefix"
        );
        assert_eq!(path("diff --git a/b.rs b/b.rs\n"), "b.rs");
        assert_eq!(path("diff --git a/my file b/my file\n"), "my file");
    }

    #[test]
    fn a_moved_file_shows_where_it_went() {
        let patch = "diff --git a/old name.rs b/new.rs\nsimilarity index 100%\n\
                     rename from old name.rs\nrename to new.rs\n";
        let file = &files(patch)[0];
        assert_eq!(file.path, "new.rs");
        assert_eq!(file.hunks, []);
    }

    #[test]
    fn quoted_paths_are_unescaped() {
        let patch = "diff --git \"a/t\\303\\251st\\tx\" \"b/t\\303\\251st\\tx\"\n";
        assert_eq!(files(patch)[0].path, "t\u{e9}st\tx");
        let moved = "diff --git a/a \"b/q\\\"\"\nrename from a\nrename to \"q\\\"\"\n";
        assert_eq!(files(moved)[0].path, "q\"");
    }

    #[test]
    fn a_binary_file_has_no_lines() {
        let patch = "diff --git a/i.png b/i.png\nindex 1..2 100644\n\
                     Binary files a/i.png and b/i.png differ\n";
        let file = &files(patch)[0];
        assert!(file.binary);
        assert_eq!(file.hunks, []);
    }

    #[test]
    fn long_lines_and_tabs_are_cut_for_the_card() {
        let long = "x".repeat(LINE_CHARS + 50);
        let patch = format!("diff --git a/a b/a\n@@ -1,2 +1,2 @@\n+{long}\n+\tcol\r\n");
        let file = &files(&patch)[0];
        assert_eq!(file.hunks[0].lines[0].text.chars().count(), LINE_CHARS);
        assert_eq!(file.hunks[0].lines[1].text, "    col");
    }

    #[test]
    fn a_header_this_reader_cannot_split_keeps_its_text() {
        assert_eq!(files("diff --git x/a yy/a\n")[0].path, "x/a yy/a");
        assert_eq!(files("diff --git \"a/x\n")[0].path, "\"a/x");
    }
}
