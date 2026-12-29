//! Reading JSON, as far as cargo, rustdoc and editors write it, and writing it.

use std::collections::HashMap;
use std::fmt::{Display, Formatter, Write};
use std::iter::Peekable;
use std::str::Chars;

/// A value.
#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Number(f64),
    Text(String),
    List(Vec<Json>),
    Object(HashMap<String, Json>),
}

impl Json {
    /// Reads a text that holds one value and nothing else.
    pub fn read(text: &str) -> Option<Json> {
        let mut rest = text.chars().peekable();
        let value = value(&mut rest)?;
        skip_space(&mut rest);
        rest.next().is_none().then_some(value)
    }

    /// The value under a name.
    pub fn get(&self, name: &str) -> &Json {
        match self {
            Json::Object(entries) => entries.get(name).unwrap_or(&Json::Null),
            _ => &Json::Null,
        }
    }

    /// The names and values that it has.
    pub fn entries(&self) -> impl Iterator<Item = (&str, &Json)> {
        let entries = match self {
            Json::Object(entries) => Some(entries),
            _ => None,
        };
        entries.into_iter().flatten().map(|(name, value)| (name.as_str(), value))
    }

    /// The one name that an object has, with its value. rustdoc says so which kind something is.
    pub fn only(&self) -> (&str, &Json) {
        self.entries().next().unwrap_or((self.text(), &Json::Null))
    }

    /// Whether it is `true`.
    pub fn is_true(&self) -> bool {
        *self == Json::Bool(true)
    }

    /// The text that it is, or an empty one.
    pub fn text(&self) -> &str {
        match self {
            Json::Text(text) => text,
            _ => "",
        }
    }

    /// The whole number that it is, or 0.
    pub fn number(&self) -> usize {
        match self {
            Json::Number(number) => *number as usize,
            _ => 0,
        }
    }

    /// The number of an item, as it is written where a number is a name.
    pub fn id(&self) -> Option<String> {
        match self {
            Json::Number(number) => Some((*number as usize).to_string()),
            _ => None,
        }
    }

    /// The items that it has.
    pub fn items(&self) -> &[Json] {
        match self {
            Json::List(items) => items,
            _ => &[],
        }
    }
}

impl Display for Json {
    fn fmt(&self, out: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Json::Null => out.write_str("null"),
            Json::Bool(one) => write!(out, "{one}"),
            Json::Number(number) => write!(out, "{number}"),
            Json::Text(text) => quoted(text, out),

            Json::List(items) => {
                let mark = |at: usize| if at == 0 { "[" } else { "," };
                for (at, item) in items.iter().enumerate() {
                    write!(out, "{}{item}", mark(at))?;
                }
                out.write_str(if items.is_empty() { "[]" } else { "]" })
            }

            Json::Object(entries) => {
                let mark = |at: usize| if at == 0 { "{" } else { "," };
                for (at, (name, value)) in entries.iter().enumerate() {
                    out.write_str(mark(at))?;
                    quoted(name, out)?;
                    write!(out, ":{value}")?;
                }
                out.write_str(if entries.is_empty() { "{}" } else { "}" })
            }
        }
    }
}

/// Writes a text between `"`.
fn quoted(text: &str, out: &mut Formatter<'_>) -> std::fmt::Result {
    out.write_char('"')?;
    for one in text.chars() {
        match one {
            '"' | '\\' => write!(out, "\\{one}")?,
            '\n' => out.write_str("\\n")?,
            one if one < ' ' => write!(out, "\\u{:04x}", one as u32)?,
            one => out.write_char(one)?,
        }
    }
    out.write_char('"')
}

/// Steps over the space before a value.
fn skip_space(rest: &mut Peekable<Chars>) {
    while rest.next_if(|one| one.is_ascii_whitespace()).is_some() {}
}

/// Steps over one character that has to be there.
fn need(rest: &mut Peekable<Chars>, mark: char) -> Option<()> {
    skip_space(rest);
    rest.next_if_eq(&mark).map(|_| ())
}

/// Reads a value.
fn value(rest: &mut Peekable<Chars>) -> Option<Json> {
    skip_space(rest);

    match rest.peek()? {
        '"' => text(rest).map(Json::Text),
        '[' => list(rest),
        '{' => object(rest),
        _ => word(rest),
    }
}

/// Reads a number, `true`, `false` or `null`.
fn word(rest: &mut Peekable<Chars>) -> Option<Json> {
    let mut word = String::new();
    while let Some(one) = rest.next_if(|one| one.is_ascii_alphanumeric() || "+-.".contains(*one)) {
        word.push(one);
    }

    match word.as_str() {
        "true" => Some(Json::Bool(true)),
        "false" => Some(Json::Bool(false)),
        "null" => Some(Json::Null),
        number => number.parse().ok().map(Json::Number),
    }
}

/// Reads values between `[` and `]`.
fn list(rest: &mut Peekable<Chars>) -> Option<Json> {
    need(rest, '[')?;
    let mut items = Vec::new();

    if need(rest, ']').is_none() {
        loop {
            items.push(value(rest)?);
            if need(rest, ',').is_none() {
                break need(rest, ']')?;
            }
        }
    }
    Some(Json::List(items))
}

/// Reads names and values between `{` and `}`.
fn object(rest: &mut Peekable<Chars>) -> Option<Json> {
    need(rest, '{')?;
    let mut entries = HashMap::new();

    if need(rest, '}').is_none() {
        loop {
            skip_space(rest);
            let name = text(rest)?;
            need(rest, ':')?;
            entries.insert(name, value(rest)?);
            if need(rest, ',').is_none() {
                break need(rest, '}')?;
            }
        }
    }
    Some(Json::Object(entries))
}

/// Reads a text with its quotes.
fn text(rest: &mut Peekable<Chars>) -> Option<String> {
    rest.next_if_eq(&'"')?;
    let mut text = String::new();

    loop {
        match rest.next()? {
            '"' => return Some(text),
            '\\' => text.push(escaped(rest)?),
            one => text.push(one),
        }
    }
}

/// Reads what stands behind a backslash.
fn escaped(rest: &mut Peekable<Chars>) -> Option<char> {
    match rest.next()? {
        'n' => Some('\n'),
        't' => Some('\t'),
        'r' => Some('\r'),
        'b' => Some('\u{8}'),
        'f' => Some('\u{c}'),
        'u' => unicode(rest),
        one => Some(one),
    }
}

/// Reads the digits behind `\u`. A character with a large number has two of them.
fn unicode(rest: &mut Peekable<Chars>) -> Option<char> {
    let mut unit = || -> Option<u32> {
        let digits: String = rest.by_ref().take(4).collect();
        u32::from_str_radix(&digits, 16).ok()
    };

    let first = unit()?;
    if !(0xd800..0xdc00).contains(&first) {
        return char::from_u32(first);
    }

    // The other half of a character with a large number.
    rest.next_if_eq(&'\\')?;
    rest.next_if_eq(&'u')?;
    let digits: String = rest.by_ref().take(4).collect();
    let second = u32::from_str_radix(&digits, 16).ok()?.checked_sub(0xdc00)?;
    char::from_u32(0x10000 + ((first - 0xd800) << 10) + second)
}
