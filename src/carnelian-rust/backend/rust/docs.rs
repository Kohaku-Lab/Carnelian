//! Texts that say what something is for.

use crate::backend::rust::text::Rust;
use crate::source::Span;

/// Writes a text as comments that begin with `mark`, `///` or `//!`.
pub fn doc(out: &mut Rust, deep: usize, mark: &str, text: &Option<String>, origin: Option<Span>) {
    for line in text.iter().flat_map(|text| lines(text)) {
        out.line(deep, format!("{mark} {line}").trim_end(), origin);
    }
}

/// The lines of a text for rustdoc. That takes lines that stand deep for Rust, and runs them as a
/// test; so they get a fence that says what they are.
fn lines(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut is_deep = false;
    let mut open: Option<Fence> = None;

    for line in text.lines().map(str::trim_end) {
        // Rust takes no such character in a comment.
        let line = line.replace('\r', "\\r");
        let was_blank = out.last().is_none_or(|last| last.is_empty());

        // The end of deep lines, before the space behind them.
        if is_deep && !line.is_empty() && !stands_deep(&line) {
            let blank = out.iter().rev().take_while(|last| last.is_empty()).count();
            out.insert(out.len() - blank, "```".to_owned());
            is_deep = false;
        }

        // A fence of the user stays, and says what is in it.
        match (&open, Fence::read(&line)) {
            (Some(begin), Some(end)) if end.closes(begin) => open = None,
            (None, Some(begin)) if !is_deep => {
                let is_bare = begin.is_bare;
                open = Some(begin);
                out.push(if is_bare { format!("{line}text") } else { line });
                continue;
            }
            _ => {}
        }

        if !is_deep && open.is_none() && was_blank && stands_deep(&line) {
            out.push("```text".to_owned());
            is_deep = true;
        }
        out.push(line);
    }

    if is_deep {
        out.push("```".to_owned());
    }
    out
}

/// Whether Markdown takes a line for code because of the space before it.
fn stands_deep(line: &str) -> bool {
    let space = line.chars().take_while(|one| one.is_whitespace());
    space.map(|one| if one == '\t' { 4 } else { 1 }).sum::<usize>() >= 4
}

/// A line of three or more marks, which begins or ends code in Markdown.
struct Fence {
    mark: char,
    count: usize,
    /// Whether nothing stands behind the marks.
    is_bare: bool,
}

impl Fence {
    /// The fence that a line is, if it is one.
    fn read(line: &str) -> Option<Fence> {
        let text = line.trim_start();
        let mark = text.chars().next().filter(|mark| "`~".contains(*mark))?;
        let behind = text.trim_start_matches(mark);
        let count = text.len() - behind.len();

        // `` ```a``` `` on one line is a word and no fence.
        let is_word = mark == '`' && behind.contains('`');
        let is_fence = count >= 3 && !is_word && !stands_deep(line);
        is_fence.then_some(Fence { mark, count, is_bare: behind.is_empty() })
    }

    /// Whether it ends what `begin` began.
    fn closes(&self, begin: &Fence) -> bool {
        self.is_bare && self.mark == begin.mark && self.count >= begin.count
    }
}
