//! The smallest pieces of a program.

use crate::source::Span;

/// What a piece is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A name or a keyword.
    Word(String),
    /// A whole number, without its underscores.
    Int(String),
    /// A number with a point or an exponent, without its underscores.
    Float(String),
    /// What stands between quotes, with its escapes read.
    Text(String),
    /// The same behind a `b`, as bytes.
    Bytes(Vec<u8>),
    /// `f"`
    FormatBegin,
    /// `t"`
    TemplateBegin,
    /// `{` in such a text
    FormatOpen,
    /// The spelling shown by `=`, the `!s` or `!r` conversion and the spec after `:`.
    FormatClose { debug: Option<String>, conversion: Option<char>, spec: Option<String> },
    /// The `"` at its end.
    FormatEnd,
    /// One of `MARKS`.
    Mark(&'static str),
    /// The lines below `rust:`, as they are.
    Rust(String),
    /// The end of a line that says something.
    Newline,
    /// The start of deeper lines.
    Indent,
    /// The end of deeper lines.
    Dedent,
    /// The end of the file.
    End,
}

/// A piece, and where it stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    pub kind: Kind,
    pub span: Span,
}

/// Every operator and bracket; a longer one stands before those it begins with.
pub const MARKS: [&str; 46] = [
    "**=", "//=", "<<=", ">>=", "...", "->", "**", "//", "==", "!=", "<=", ">=", "<<", ">>", ":=",
    "+=", "-=", "*=", "/=", "%=", "|=", "&=", "^=", "(", ")", "[", "]", "{", "}", ",", ":", ".",
    "+", "-", "*", "/", "%", "<", ">", "=", "|", "@", "&", "^", "~", ";",
];

/// Every word that cannot be a name.
pub const KEYWORDS: [&str; 43] = [
    "False",
    "None",
    "True",
    "and",
    "as",
    "assert",
    "async",
    "await",
    "break",
    "case",
    "class",
    "continue",
    "def",
    "del",
    "elif",
    "else",
    "enum",
    "except",
    "finally",
    "for",
    "from",
    "global",
    "if",
    "implement",
    "import",
    "in",
    "is",
    "lambda",
    "match",
    "mutable",
    "nonlocal",
    "not",
    "or",
    "pass",
    "raise",
    "return",
    "stop",
    "struct",
    "trait",
    "try",
    "while",
    "with",
    "yield",
];

/// Whether `word` belongs to the language.
pub fn is_keyword(word: &str) -> bool {
    KEYWORDS.contains(&word)
}

impl Kind {
    /// The piece as a message names it.
    pub fn say(&self) -> String {
        match self {
            Kind::Word(text) | Kind::Int(text) | Kind::Float(text) => format!("`{text}`"),
            Kind::Text(_) | Kind::FormatBegin | Kind::FormatEnd => "a text".to_owned(),
            Kind::TemplateBegin => "a template".to_owned(),
            Kind::Bytes(_) => "bytes".to_owned(),
            Kind::FormatOpen => "`{`".to_owned(),
            Kind::FormatClose { .. } => "`}`".to_owned(),
            Kind::Mark(mark) => format!("`{mark}`"),

            Kind::Rust(_) => "Rust".to_owned(),
            Kind::Newline => "the end of the line".to_owned(),
            Kind::Indent => "a deeper line".to_owned(),
            Kind::Dedent => "the end of the block".to_owned(),
            Kind::End => "the end of the file".to_owned(),
        }
    }
}
