//! Which lines of Rust begin inside of a text. There every space counts.

/// What stands around a place in Rust.
#[derive(Clone, Copy)]
enum Around {
    Code,
    /// `"..."`
    Text,
    /// `r#"..."#`, with the number of `#`.
    Raw(usize),
    /// Comments between `/*` and `*/`, one in the other.
    Comment(usize),
}

/// Reads Rust line by line, and knows whether a text goes on.
pub struct Texts {
    around: Around,
}

impl Texts {
    /// Before the first line.
    pub fn new() -> Self {
        Self { around: Around::Code }
    }

    /// Whether the next line begins inside of a text.
    pub fn is_open(&self) -> bool {
        matches!(self.around, Around::Text | Around::Raw(_))
    }

    /// Goes behind a line.
    pub fn pass(&mut self, line: &str) {
        self.visit(line, |_| {});
    }

    /// Visits the words and marks of a line outside of comments and texts.
    pub fn visit(&mut self, line: &str, mut code: impl FnMut(&str)) {
        let mut rest = line;

        while let Some(one) = rest.chars().next() {
            let (len, next) = match self.around {
                Around::Code => in_code(rest, one),
                Around::Text => in_text(rest, one),
                Around::Raw(marks) => in_raw(rest, one, marks),
                Around::Comment(deep) => in_comment(rest, one, deep),
            };

            if matches!(self.around, Around::Code)
                && matches!(next, Around::Code)
                && !one.is_whitespace()
                && !rest.starts_with("//")
            {
                if &rest[..len] == "r" && rest[len..].starts_with('#') {
                    rest = &rest[len + 1..];
                    continue;
                }
                code(&rest[..len]);
            }

            self.around = next;
            rest = &rest[len..];
        }
    }
}

/// The length of the next piece of code, and what stands around the place behind it.
fn in_code(rest: &str, one: char) -> (usize, Around) {
    if rest.starts_with("//") {
        return (rest.len(), Around::Code);
    }
    if rest.starts_with("/*") {
        return (2, Around::Comment(1));
    }

    match one {
        '"' => (1, Around::Text),
        '\'' => (quoted(rest), Around::Code),
        _ if one.is_alphanumeric() || one == '_' => word(rest),
        _ => (one.len_utf8(), Around::Code),
    }
}

/// The length of a word. Some of them begin a text in which a backslash means nothing.
fn word(rest: &str) -> (usize, Around) {
    let is_part = |one: char| one.is_alphanumeric() || one == '_';
    let len = rest.find(|one| !is_part(one)).unwrap_or(rest.len());

    let behind = rest[len..].trim_start_matches('#');
    let marks = rest.len() - len - behind.len();
    match ["r", "br", "cr"].contains(&&rest[..len]) && behind.starts_with('"') {
        true => (len + marks + 1, Around::Raw(marks)),
        false => (len, Around::Code),
    }
}

/// The length of a character such as `'"'`, or of the mark that begins a lifetime.
fn quoted(rest: &str) -> usize {
    let line = rest.lines().next().unwrap_or("");
    let mut inside = line.chars().skip(1);

    match (inside.next(), inside.next()) {
        (Some('\\'), Some(escaped)) => {
            let begin = 2 + escaped.len_utf8();
            line[begin..].find('\'').map_or(1, |far| begin + far + 1)
        }
        (Some(one), Some('\'')) => one.len_utf8() + 2,
        _ => 1,
    }
}

/// The next piece of a text.
fn in_text(rest: &str, one: char) -> (usize, Around) {
    match one {
        '"' => (1, Around::Code),
        '\\' => {
            let escaped = rest[1..].chars().next();
            (1 + escaped.map_or(0, char::len_utf8), Around::Text)
        }
        _ => (one.len_utf8(), Around::Text),
    }
}

/// The next piece of a text that ends with a quote and so many `#`.
fn in_raw(rest: &str, one: char, marks: usize) -> (usize, Around) {
    let is_end = one == '"' && rest[1..].starts_with(&"#".repeat(marks));
    match is_end {
        true => (1 + marks, Around::Code),
        false => (one.len_utf8(), Around::Raw(marks)),
    }
}

/// The next piece of a comment.
fn in_comment(rest: &str, one: char, deep: usize) -> (usize, Around) {
    if rest.starts_with("/*") {
        return (2, Around::Comment(deep + 1));
    }
    if !rest.starts_with("*/") {
        return (one.len_utf8(), Around::Comment(deep));
    }
    (2, if deep > 1 { Around::Comment(deep - 1) } else { Around::Code })
}
