//! How texts, numbers and comments are written.

use crate::syntax::layout::pieces::line::WIDTH;
use crate::syntax::layout::pieces::width::width;

/// A comment with a space behind its `#`.
pub fn comment(written: &str) -> String {
    let said = written.trim_end().trim_start_matches('#');
    let marks = written.len() - written.trim_start_matches('#').len();
    let is_plain = marks > 1 || said.is_empty() || said.starts_with([' ', '!', ':', '\'']);

    let space = if is_plain { "" } else { " " };
    format!("{}{space}{said}", "#".repeat(marks))
}

/// A number with small letters in it, and large ones for the digits of a `0xFF`.
pub fn number(written: &str) -> String {
    let small = written.to_lowercase();
    match small.strip_prefix("0x") {
        Some(digits) => format!("0x{}", digits.to_uppercase()),
        None => crate::syntax::lexer::decimal(small),
    }
}

/// A text between `"`, unless that needs more backslashes.
pub fn quoted(written: &str) -> String {
    let begin = written.find(['"', '\'']).unwrap_or(0);
    let (prefix, rest) = written.split_at(begin);
    let prefix = prefix.to_ascii_lowercase();
    let kind = prefix.strip_prefix('u').unwrap_or(&prefix);
    let quote = &rest[..1];
    if rest.len() >= 6 && rest.starts_with(&quote.repeat(3)) {
        return long(kind, rest);
    }
    let body = &rest[1..rest.len() - 1];

    // Where a backslash means itself, or values stand between, nothing is changed but the quotes.
    if kind.contains(['r', 'f', 't']) {
        let has_escape = kind.contains(['f', 't']) && body.contains("\\'");
        let is_free = quote == "'" && !body.contains('"') && !has_escape;
        return if is_free { format!("{kind}\"{body}\"") } else { format!("{kind}{rest}") };
    }

    let other = if quote == "\"" { '\'' } else { '"' };
    let body = without(body, other);
    let changed = with_other(&body, other);
    let count = |text: &str| text.matches('\\').count();
    let is_better = match quote {
        "\"" => count(&changed) < count(&body),
        _ => count(&changed) <= count(&body),
    };
    match is_better {
        true => format!("{kind}{other}{changed}{other}"),
        false => format!("{kind}{quote}{body}{quote}"),
    }
}

/// A text between three quotes.
fn long(kind: &str, rest: &str) -> String {
    let body = &rest[3..rest.len() - 3];
    let is_free = rest.starts_with('\'') && !body.contains("\"\"\"") && !body.ends_with('"');
    match is_free {
        true => format!("{kind}\"\"\"{body}\"\"\""),
        false => format!("{kind}{rest}"),
    }
}

/// A text without a backslash before each `quote`, which does not end it.
fn without(body: &str, quote: char) -> String {
    let (mut made, mut rest) = (String::new(), body.chars());
    while let Some(one) = rest.next() {
        match (one, rest.clone().next()) {
            ('\\', Some(next)) => {
                rest.next();
                if next != quote {
                    made.push('\\');
                }
                made.push(next);
            }

            _ => made.push(one),
        }
    }

    made
}

/// A text for between two of the `other` quotes.
fn with_other(body: &str, other: char) -> String {
    let own = if other == '"' { '\'' } else { '"' };
    let (mut made, mut is_escaped) = (String::new(), false);
    for one in without(body, own).chars() {
        if one == other && !is_escaped {
            made.push('\\');
        }
        made.push(one);
        is_escaped = one == '\\' && !is_escaped;
    }
    made
}

/// A text that says what something is for, whose lines begin `depth` steps from the left edge.
pub fn docs(written: &str, depth: usize) -> String {
    let begin = written.find('"').unwrap_or(0);
    let marks = if written[begin..].starts_with("\"\"\"") { 3 } else { 1 };
    let has_join = written.lines().any(|line| line.trim_end().ends_with('\\'));
    if !written[begin..].starts_with('"') || has_join || begin > 0 {
        return written.to_owned();
    }

    let space = "    ".repeat(depth);
    let body = &written[marks..written.len() - marks];
    let mut body =
        if body.contains('\n') { indented(body, &space) } else { body.trim().to_owned() };

    // A quote at an end would belong to the marks.
    if body.starts_with('"') {
        body.insert(0, ' ');
    }
    if body.ends_with('"') || body.len() > body.trim_end_matches('\\').len() {
        body.push(' ');
    }

    let quote = "\"".repeat(marks);
    let last = body.rsplit('\n').next().unwrap_or("");
    let is_wide = body.contains('\n') && width(last) + marks > WIDTH;
    let end = if is_wide { format!("\n{space}") } else { String::new() };
    format!("{quote}{body}{end}{quote}")
}

/// The lines of a text behind `space`, without what all but the first have before them.
fn indented(body: &str, space: &str) -> String {
    let lines: Vec<&str> = body.split('\n').collect();
    let depth = |line: &str| line.len() - line.trim_start().len();
    let filled = lines[1..].iter().filter(|line| !line.trim().is_empty());
    let margin = filled.map(|line| depth(line)).min().unwrap_or(usize::MAX);

    let mut made = vec![lines[0].trim().to_owned()];
    for (at, line) in lines.iter().enumerate().skip(1) {
        let line = line.get(margin..).unwrap_or("").trim_end();
        let is_kept = !line.is_empty() || at + 1 == lines.len();
        made.push(if is_kept { format!("{space}{line}") } else { String::new() });
    }
    made.join("\n")
}
