//! The lines of a file, each as pieces, with the comments where they belong.

use crate::source::Span;
use crate::syntax::layout::pieces::brackets::{with_brackets, with_optional};
use crate::syntax::layout::pieces::roles::settle;
use crate::syntax::layout::pieces::texts::{comment, number, quoted};
use crate::syntax::layout::pieces::{Kind, Leaf, Line};
use crate::syntax::lexer::{comments, lex};
use crate::syntax::token::{Kind as Token, KEYWORDS};

/// What a row is.
#[derive(Clone, Debug)]
pub enum What {
    Code(Line),
    Comment(String),
    /// Lines of Rust, as they are.
    Rust(String),
}

/// A line of a program before it is split.
#[derive(Clone, Debug)]
pub struct Row {
    pub what: What,
    pub depth: usize,
    /// How many empty lines stand before it.
    pub gap: usize,
}

/// The words that begin a block, when the line has a `:`.
const HEADS: [&str; 18] = [
    "async",
    "case",
    "class",
    "def",
    "elif",
    "else",
    "enum",
    "except",
    "finally",
    "for",
    "if",
    "implement",
    "match",
    "struct",
    "trait",
    "try",
    "while",
    "with",
];

/// Reads a text without mistakes.
pub fn rows(text: &str) -> Vec<Row> {
    let mut reader = Reader {
        text,
        comments: comments(text),
        at: 0,
        rows: Vec::new(),
        leaves: Vec::new(),
        start: 0,
        columns: vec![0],
        before: vec![0],
        waiting: Vec::new(),
        arms: None,
    };

    reader.read();
    reader.rows
}

/// What was read so far.
struct Reader<'a> {
    text: &'a str,
    comments: Vec<Span>,
    /// The next comment.
    at: usize,
    rows: Vec<Row>,
    /// The line that is not over yet, and where it began.
    leaves: Vec<Leaf>,
    start: usize,
    /// The column of each block around this line, and around the one before.
    columns: Vec<usize>,
    before: Vec<usize>,
    /// Comments whose depth the next line decides.
    waiting: Vec<Span>,
    /// How deep the cases stand that give a value.
    arms: Option<usize>,
}

impl Reader<'_> {
    /// Goes through all tokens.
    fn read(&mut self) {
        let (tokens, _) = lex(self.text);
        let mut formats: Vec<usize> = Vec::new();

        for token in &tokens {
            // A text with values in it is one piece.
            match token.kind {
                Token::FormatBegin | Token::TemplateBegin => formats.push(token.span.start),
                Token::FormatEnd => {
                    let start = formats.pop().unwrap_or(token.span.start);
                    if formats.is_empty() {
                        self.comments_before(start);
                        self.piece(Kind::Text, quoted(&self.text[start..token.span.end]), start);
                    }
                    continue;
                }

                _ => {}
            }

            if !formats.is_empty() {
                continue;
            }

            self.comments_before(token.span.start);
            let written = &self.text[token.span.start..token.span.end];
            match &token.kind {
                Token::Indent => self.columns.push(written.len()),
                Token::Dedent => drop(self.columns.pop()),
                Token::Newline => self.end_line(),
                Token::End => self.settle_comments(),

                Token::Rust(lines) => {
                    let depth = self.columns.len();
                    self.rows.push(Row { what: What::Rust(lines.clone()), depth, gap: 0 });
                }
                kind => {
                    let (kind, text) = shown(kind, written);
                    self.piece(kind, text, token.span.start);
                }
            }
        }
    }

    /// Adds a piece to the line.
    fn piece(&mut self, kind: Kind, text: String, start: usize) {
        if self.leaves.is_empty() {
            self.settle_comments();
            self.start = start;
        }
        self.leaves.push(Leaf::new(self.leaves.len(), kind, text));
    }

    /// Takes the comments that stand before a place.
    fn comments_before(&mut self, place: usize) {
        while let Some(span) = self.comments.get(self.at).filter(|one| one.start < place).copied() {
            self.at += 1;
            let said = comment(&self.text[span.start..span.end]);
            let line = self.text[..span.start].rfind('\n').map_or(0, |at| at + 1);
            let is_alone = self.text[line..span.start].trim().is_empty();

            match self.leaves.last_mut() {
                None => self.waiting.push(span),
                Some(_) if is_alone => {
                    let id = self.leaves.len();
                    self.leaves.push(Leaf::new(id, Kind::Comment, said));
                }
                Some(leaf) => leaf.notes.push(said),
            }
        }
    }

    /// Gives the waiting comments the depth of the block that they stand in.
    fn settle_comments(&mut self) {
        let now = self.columns.len() - 1;
        let mut most = self.before.len() - 1;

        for span in std::mem::take(&mut self.waiting) {
            let line = self.text[..span.start].rfind('\n').map_or(0, |at| at + 1);
            let column = span.start - line;
            let deep = self.before.iter().rposition(|one| *one <= column).unwrap_or(0);
            most = most.min(deep).max(now);

            let what = What::Comment(comment(&self.text[span.start..span.end]));
            self.rows.push(Row { what, depth: most, gap: self.gap(span.start) });
        }
        self.before.clone_from(&self.columns);
    }

    /// How many empty lines stand before the line of a place.
    fn gap(&self, place: usize) -> usize {
        let line = self.text[..place].rfind('\n').map_or(0, |at| at + 1);
        let above = self.text[..line].lines().rev();
        above.take_while(|line| line.trim().is_empty()).count()
    }

    /// Ends the line, and gives what stands behind its `:` a line of its own.
    fn end_line(&mut self) {
        let mut leaves = std::mem::take(&mut self.leaves);
        if leaves.is_empty() {
            return;
        }
        contextual_words(&mut leaves);
        with_brackets(&mut leaves);
        settle(&mut leaves);

        let (mut depth, gap) = (self.columns.len() - 1, self.gap(self.start));
        if self.arms.is_some_and(|arms| depth < arms) {
            self.arms = None;
        }
        let is_value = self.arms == Some(depth);
        let mut head = if is_value { None } else { block_of(&leaves) };
        if takes_match(&leaves) {
            self.arms = Some(depth + 1);
        }

        let mut gap = gap;
        loop {
            let rest = head.map_or(Vec::new(), |at| leaves.split_off(at + 1));
            let leaves_here = std::mem::replace(&mut leaves, rest);
            let line = Line { depth, leaves: with_optional(leaves_here), ..Line::default() };
            self.rows.push(Row { what: What::Code(line), depth, gap });

            if leaves.is_empty() {
                return;
            }
            leaves[0].has_space = false;
            (depth, gap, head) = (depth + 1, 0, None);
        }
    }
}

/// A match subject or case pattern can begin with a parenthesis that is not a call.
fn contextual_words(leaves: &mut [Leaf]) {
    let Some(colon) = colon_of(leaves) else { return };
    if colon > 1 && leaves[0].is("case") {
        leaves[0].kind = Kind::Keyword;
    }

    if colon + 1 != leaves.len() {
        return;
    }
    for at in 0..colon.saturating_sub(1) {
        if leaves[at].is("match")
            && (at == 0 || leaves[at - 1].is("=") || leaves[at - 1].is("return"))
        {
            leaves[at].kind = Kind::Keyword;
        }
    }
}

/// The place of the `:` that begins a block, when something stands behind it.
fn block_of(leaves: &[Leaf]) -> Option<usize> {
    let first = &leaves[0];
    let is_head = first.kind == Kind::Keyword && HEADS.contains(&first.text.as_str());
    let at = colon_of(leaves).filter(|_| is_head)?;
    (at + 1 < leaves.len()).then_some(at)
}

/// The place of the first `:` outside of brackets that belongs to no `lambda`.
pub fn colon_of(leaves: &[Leaf]) -> Option<usize> {
    let (mut deep, mut lambdas) = (0, 0);
    for (at, leaf) in leaves.iter().enumerate() {
        match leaf.kind {
            Kind::Open => deep += 1,
            Kind::Close => deep -= 1,
            _ if deep > 0 => {}
            _ if leaf.is("lambda") => lambdas += 1,
            _ if leaf.is(":") && lambdas > 0 => lambdas -= 1,
            _ if leaf.is(":") => return Some(at),
            _ => {}
        }
    }

    None
}

/// Whether a line takes what a `match` gives, whose cases are values.
fn takes_match(leaves: &[Leaf]) -> bool {
    let is_block = leaves.last().is_some_and(|leaf| leaf.is(":"));
    let at = leaves.iter().position(|leaf| leaf.is("match"));
    is_block
        && at.is_some_and(|at| at > 0 && (leaves[at - 1].is("=") || leaves[at - 1].is("return")))
}

/// What a token is here, and how it is written.
fn shown(token: &Token, written: &str) -> (Kind, String) {
    let kind = match token {
        Token::Word(word) if KEYWORDS.contains(&word.as_str()) => Kind::Keyword,
        Token::Word(_) => Kind::Name,
        Token::Int(_) | Token::Float(_) => return (Kind::Number, number(written)),
        Token::Text(_) | Token::Bytes(_) => return (Kind::Text, quoted(written)),
        Token::Mark("(" | "[" | "{") => Kind::Open,
        Token::Mark(")" | "]" | "}") => Kind::Close,
        _ => Kind::Mark,
    };
    (kind, written.to_owned())
}
