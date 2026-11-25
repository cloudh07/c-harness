//! A reply cut into its prose and its fenced code blocks. The thread draws each code block on its
//! own, under a header that names its language and holds Copy, so the cut has to know where a
//! fence opens and closes while the reply is still arriving: a block is a block from its first
//! line, and its Copy waits for the closing fence.
//!
//! Fences follow the `CommonMark` rules: three or more backticks or tildes, indented at most three spaces; a
//! backtick fence's info string holds no backtick; the closing fence uses the same mark, runs at
//! least as long, and has nothing after it but spaces. A fence that never closes runs to the end.
//! Fences inside a list item or a quote stay in the prose, which draws them itself.

/// Up to this many spaces may come before a fence.
const MOST_INDENT: usize = 3;
/// The shortest run of marks that makes a fence.
const SHORTEST_FENCE: usize = 3;

/// One piece of a reply, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Block {
    /// Markdown between fences, drawn as text.
    Prose(String),
    /// A fenced code block.
    Code(Code),
}

/// A fenced code block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Code {
    /// The info string's first word, which names the language; empty when there is none.
    pub label: String,
    /// The code, without its fences and without the line break before the closing fence.
    pub text: String,
    /// The reply is still arriving and the closing fence has not come yet, so Copy waits.
    pub open: bool,
}

impl Block {
    /// How many characters the block shows.
    fn chars(&self) -> usize {
        match self {
            Block::Prose(text) => text.chars().count(),
            Block::Code(code) => code.text.chars().count(),
        }
    }
}

/// The end of a reply that the thread can hold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tail {
    /// Where the first kept block stands in the whole reply, so a block keeps its place, and
    /// what was drawn for it, as more of the reply arrives.
    pub first: usize,
    pub blocks: Vec<Block>,
    /// Something before the kept blocks was left out.
    pub clipped: bool,
}

/// The last blocks that fit in `budget` characters, whole. When even the last block is longer,
/// it alone is kept, cut to its last lines that fit.
pub fn tail(mut blocks: Vec<Block>, budget: usize) -> Tail {
    let mut used = 0;
    let mut first = blocks.len();
    for block in blocks.iter().rev() {
        used += block.chars();
        if used > budget {
            break;
        }
        first -= 1;
    }
    if first == blocks.len()
        && let Some(last) = blocks.pop()
    {
        first = blocks.len();
        return Tail {
            first,
            blocks: vec![last_lines_of(last, budget)],
            clipped: true,
        };
    }
    Tail {
        first,
        blocks: blocks.split_off(first),
        clipped: first > 0,
    }
}

/// `block` with only its last lines that fit in `budget` characters.
fn last_lines_of(block: Block, budget: usize) -> Block {
    match block {
        Block::Prose(text) => Block::Prose(last_lines(&text, budget).to_owned()),
        Block::Code(code) => Block::Code(Code {
            text: last_lines(&code.text, budget).to_owned(),
            ..code
        }),
    }
}

/// The end of `text` that fits in `budget` characters, starting at a line where it can. A last
/// line longer than the budget is cut inside.
fn last_lines(text: &str, budget: usize) -> &str {
    let (shown, clipped) = super::last_chars(text, budget);
    let cut_at_a_line = text[..text.len() - shown.len()].ends_with('\n');
    if !clipped || cut_at_a_line {
        return shown;
    }
    match shown.split_once('\n') {
        Some((_, rest)) if !rest.is_empty() => rest,
        _ => shown,
    }
}

/// The reply's blocks in order. While the reply is `arriving`, a last line that could still grow
/// into a fence is held back, so a lone backtick never flashes as text, and a block whose closing
/// fence has not come is `open`. Once the reply stops, an unclosed block is simply the rest of it.
pub fn blocks(reply: &str, arriving: bool) -> Vec<Block> {
    let text = reply.replace("\r\n", "\n");
    let mut lines: Vec<&str> = text.split('\n').collect();
    // The part after the last line break is a line still arriving; it is "" when the reply ends
    // in a line break.
    let tail = lines.pop().unwrap_or_default();
    let mut cut = Cutter::default();
    for line in lines {
        cut.line(line);
    }
    let fence = cut.code.as_ref().map(|code| &code.fence);
    let held_back = arriving && grows_into_fence(tail, fence);
    if !tail.is_empty() && !held_back {
        cut.line(tail);
    }
    cut.finish(arriving)
}

/// The fence a code block opened with.
struct Fence {
    mark: char,
    len: usize,
    indent: usize,
}

/// A code block whose closing fence has not come yet.
struct Open<'a> {
    fence: Fence,
    label: &'a str,
    lines: Vec<&'a str>,
}

impl Open<'_> {
    fn into_code(self, open: bool) -> Code {
        Code {
            label: self.label.to_owned(),
            text: self.lines.join("\n"),
            open,
        }
    }
}

/// Walks a reply line by line, gathering prose until a fence opens and code until it closes.
#[derive(Default)]
struct Cutter<'a> {
    blocks: Vec<Block>,
    prose: Vec<&'a str>,
    code: Option<Open<'a>>,
}

impl<'a> Cutter<'a> {
    fn line(&mut self, line: &'a str) {
        if let Some(mut code) = self.code.take() {
            if closes(line, &code.fence) {
                self.blocks.push(Block::Code(code.into_code(false)));
            } else {
                code.lines.push(dedent(line, code.fence.indent));
                self.code = Some(code);
            }
            return;
        }
        match opener(line) {
            Some((fence, info)) => {
                self.flush_prose();
                self.code = Some(Open {
                    fence,
                    label: first_word(info),
                    lines: Vec::new(),
                });
            }
            None => self.prose.push(line),
        }
    }

    /// Ends the prose gathered so far as one block; blank prose makes none.
    fn flush_prose(&mut self) {
        let text = self.prose.join("\n");
        self.prose.clear();
        if !text.trim().is_empty() {
            self.blocks
                .push(Block::Prose(text.trim_matches('\n').to_owned()));
        }
    }

    fn finish(mut self, arriving: bool) -> Vec<Block> {
        self.flush_prose();
        if let Some(code) = self.code.take() {
            self.blocks.push(Block::Code(code.into_code(arriving)));
        }
        self.blocks
    }
}

/// How far `line` is indented and the rest of it, or `None` when it is indented too far to be a
/// fence.
fn after_indent(line: &str) -> Option<(usize, &str)> {
    let rest = line.trim_start_matches(' ');
    let indent = line.len() - rest.len();
    (indent <= MOST_INDENT).then_some((indent, rest))
}

/// The fence mark that starts `rest` and how many of it run there.
fn marks(rest: &str) -> Option<(char, usize)> {
    let mark = rest.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    Some((mark, rest.len() - rest.trim_start_matches(mark).len()))
}

/// The fence `line` opens and its info string, if it opens one.
fn opener(line: &str) -> Option<(Fence, &str)> {
    let (indent, rest) = after_indent(line)?;
    let (mark, len) = marks(rest)?;
    let info = rest[len..].trim();
    let fence = len >= SHORTEST_FENCE && !(mark == '`' && info.contains('`'));
    fence.then_some((Fence { mark, len, indent }, info))
}

/// Whether `line` closes a block opened with `fence`.
fn closes(line: &str, fence: &Fence) -> bool {
    let Some((_, rest)) = after_indent(line) else {
        return false;
    };
    marks(rest).is_some_and(|(mark, len)| {
        mark == fence.mark && len >= fence.len && rest[len..].trim().is_empty()
    })
}

/// Whether a line still arriving is only marks that more of the same could make a fence of: a
/// fence that opens when no block is open, or the closing fence of the block that is.
fn grows_into_fence(line: &str, fence: Option<&Fence>) -> bool {
    let Some((_, rest)) = after_indent(line) else {
        return false;
    };
    let Some((mark, len)) = marks(rest) else {
        return false;
    };
    if len != rest.len() {
        return false;
    }
    match fence {
        None => len < SHORTEST_FENCE,
        Some(fence) => mark == fence.mark && len < fence.len,
    }
}

/// `line` with up to `indent` leading spaces taken off, as a fence indented that far asks.
fn dedent(line: &str, indent: usize) -> &str {
    let spaces = line.len() - line.trim_start_matches(' ').len();
    &line[spaces.min(indent)..]
}

fn first_word(info: &str) -> &str {
    info.split_whitespace().next().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prose(text: &str) -> Block {
        Block::Prose(text.to_owned())
    }

    fn code(label: &str, text: &str, open: bool) -> Block {
        Block::Code(Code {
            label: label.to_owned(),
            text: text.to_owned(),
            open,
        })
    }

    #[test]
    fn a_reply_without_fences_is_one_block_of_prose() {
        assert_eq!(
            blocks(
                "Two changes fix the race:\n\n- Wait.\n- Name the file.",
                false
            ),
            [prose(
                "Two changes fix the race:\n\n- Wait.\n- Name the file."
            )]
        );
    }

    #[test]
    fn nothing_makes_no_blocks() {
        assert_eq!(blocks("", true), []);
        assert_eq!(blocks("\n  \n", false), []);
    }

    #[test]
    fn a_fence_cuts_the_prose_around_it() {
        let reply = "The fix waits for the writer first:\n\n```rust\nself.writer.settled().await?;\n\
                     let manifest = Manifest::read(&path)?;\n```\n\nThat closes the gap.\n";
        assert_eq!(
            blocks(reply, false),
            [
                prose("The fix waits for the writer first:"),
                code(
                    "rust",
                    "self.writer.settled().await?;\nlet manifest = Manifest::read(&path)?;",
                    false
                ),
                prose("That closes the gap."),
            ]
        );
    }

    #[test]
    fn a_block_whose_fence_has_not_closed_is_open_while_the_reply_arrives() {
        let reply =
            "The fix waits for the writer first:\n```rust\nself.writer.settled().await?;\nlet m";
        assert_eq!(
            blocks(reply, true),
            [
                prose("The fix waits for the writer first:"),
                code("rust", "self.writer.settled().await?;\nlet m", true),
            ]
        );
        // Once the reply stops, the unclosed block is the rest of it and Copy is ready.
        assert_eq!(
            blocks(reply, false)[1],
            code("rust", "self.writer.settled().await?;\nlet m", false)
        );
    }

    #[test]
    fn a_block_is_a_block_from_its_first_line() {
        assert_eq!(blocks("Here:\n```", true)[1], code("", "", true));
        assert_eq!(blocks("Here:\n```rust\n", true)[1], code("rust", "", true));
    }

    #[test]
    fn marks_that_could_still_become_a_fence_are_held_back_while_arriving() {
        assert_eq!(blocks("Here:\n``", true), [prose("Here:")]);
        assert_eq!(blocks("Here:\n  ~", true), [prose("Here:")]);
        // Inside a block, the start of its closing fence waits too.
        assert_eq!(
            blocks("```\nlet x = 1;\n``", true),
            [code("", "let x = 1;", true)]
        );
        // Once the reply stops, or once the line ends, the marks are what they are.
        assert_eq!(blocks("Here:\n``", false), [prose("Here:\n``")]);
        assert_eq!(blocks("Here:\n``\nmore", true), [prose("Here:\n``\nmore")]);
        // Marks with words after them are not a fence in the making.
        assert_eq!(
            blocks("`restore()` reads", true),
            [prose("`restore()` reads")]
        );
    }

    #[test]
    fn tildes_make_a_fence_that_backticks_do_not_close() {
        assert_eq!(
            blocks("~~~ toml\n```\nname = \"x\"\n~~~\n", false),
            [code("toml", "```\nname = \"x\"", false)]
        );
    }

    #[test]
    fn a_closing_fence_runs_at_least_as_long_as_the_opening_one() {
        assert_eq!(
            blocks("````md\n```\ninner\n```\n`````\nafter", false),
            [code("md", "```\ninner\n```", false), prose("after")]
        );
    }

    #[test]
    fn a_closing_fence_has_nothing_after_it_but_spaces() {
        assert_eq!(
            blocks("```\na\n``` not yet\n```  \nb", false),
            [code("", "a\n``` not yet", false), prose("b")]
        );
    }

    #[test]
    fn a_backtick_in_the_info_string_makes_it_inline_code() {
        assert_eq!(
            blocks("``` `x` ```\nnext", false),
            [prose("``` `x` ```\nnext")]
        );
    }

    #[test]
    fn four_spaces_in_is_too_far_for_a_fence() {
        assert_eq!(
            blocks("    ```\n    code", false),
            [prose("    ```\n    code")]
        );
    }

    #[test]
    fn an_indented_fence_takes_its_indent_off_the_code() {
        assert_eq!(
            blocks("  ```sh\n  cargo test\n    -p ch-app\n cd ..\n  ```", false),
            [code("sh", "cargo test\n  -p ch-app\ncd ..", false)]
        );
    }

    #[test]
    fn the_label_is_the_first_word_of_the_info_string() {
        assert_eq!(
            blocks("```rust title=\"restore.rs\"\nfn f() {}\n```", false),
            [code("rust", "fn f() {}", false)]
        );
    }

    #[test]
    fn windows_line_breaks_cut_the_same_way() {
        assert_eq!(
            blocks("Run:\r\n```sh\r\ncargo test\r\n```\r\nDone.", false),
            [
                prose("Run:"),
                code("sh", "cargo test", false),
                prose("Done.")
            ]
        );
    }

    #[test]
    fn text_in_any_script_passes_through_whole() {
        assert_eq!(
            blocks("Sửa lỗi:\n```rust\n// đợi writer\n```\nXong ✓", false),
            [
                prose("Sửa lỗi:"),
                code("rust", "// đợi writer", false),
                prose("Xong ✓"),
            ]
        );
    }

    #[test]
    fn a_reply_that_fits_is_kept_whole() {
        let reply = vec![prose("abc"), code("sh", "ls", false)];
        assert_eq!(
            tail(reply.clone(), 5),
            Tail {
                first: 0,
                blocks: reply,
                clipped: false
            }
        );
        assert_eq!(
            tail(Vec::new(), 0),
            Tail {
                first: 0,
                blocks: Vec::new(),
                clipped: false
            }
        );
    }

    #[test]
    fn the_last_whole_blocks_that_fit_are_kept_and_keep_their_place() {
        let reply = vec![prose("aaaa"), code("", "bb", false), prose("cc")];
        assert_eq!(
            tail(reply, 4),
            Tail {
                first: 1,
                blocks: vec![code("", "bb", false), prose("cc")],
                clipped: true
            }
        );
    }

    #[test]
    fn a_last_block_too_long_alone_keeps_its_last_lines() {
        let reply = vec![prose("intro"), code("rust", "one\ntwo\nthree", true)];
        assert_eq!(
            tail(reply, 10),
            Tail {
                first: 1,
                blocks: vec![code("rust", "two\nthree", true)],
                clipped: true
            }
        );
    }

    #[test]
    fn a_cut_starts_at_a_line_unless_one_line_is_too_long() {
        assert_eq!(
            last_lines("ab\ncd\nef", 5),
            "cd\nef",
            "the budget ends at a line"
        );
        assert_eq!(
            last_lines("ab\ncd\nef", 4),
            "ef",
            "inside a line: skip to the next"
        );
        assert_eq!(
            last_lines("abcdef", 3),
            "def",
            "one long line is cut inside"
        );
        assert_eq!(
            last_lines("ab\ncdef", 3),
            "def",
            "the last line alone is too long"
        );
        assert_eq!(last_lines("ăâ\nđê", 2), "đê", "characters, not bytes");
        assert_eq!(last_lines("short", 10), "short");
    }

    #[test]
    fn blank_lines_inside_a_block_are_kept() {
        assert_eq!(
            blocks("```\na\n\nb\n\n```", false),
            [code("", "a\n\nb\n", false)]
        );
    }
}
