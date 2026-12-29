//! Text and number literals in Python default arguments.

/// Formats a default, including literals inside lists, tuples and dicts.
pub(super) fn literal(value: &str) -> String {
    let mut out = String::new();
    let mut chars = value.chars().peekable();
    while let Some(first) = chars.next() {
        match first {
            '"' | '\'' => {
                let mut body = String::new();
                while let Some(ch) = chars.next() {
                    if ch == first {
                        break;
                    }
                    body.push(ch);
                    if ch == '\\' {
                        body.extend(chars.next());
                    }
                }

                out += &quoted(&body);
            }
            '0'..='9' => {
                let mut number = first.to_string();
                while let Some(ch) =
                    chars.next_if(|ch| ch.is_ascii_alphanumeric() || "._+-".contains(*ch))
                {
                    number.push(ch);
                }
                out += &normalized(&number);
            }
            ch => out.push(ch),
        }
    }
    out
}

/// Prefers double quotes unless single quotes leave fewer escapes.
fn quoted(body: &str) -> String {
    let single = body.matches('"').count() > body.matches('\'').count();
    let quote = if single { '\'' } else { '"' };
    let mut out = quote.to_string();
    let mut chars = body.chars();

    while let Some(ch) = chars.next() {
        if ch == '\\' {
            if let Some(next) = chars.next() {
                if next == quote || !matches!(next, '"' | '\'') {
                    out.push('\\');
                }
                out.push(next);
            }
            continue;
        }

        if ch == quote {
            out.push('\\');
        }
        out.push(ch);
    }

    out.push(quote);
    out
}

/// Writes a float exponent in lowercase without a redundant plus sign.
fn normalized(number: &str) -> String {
    if number.starts_with("0x") || number.starts_with("0X") {
        return format!("0x{}", number[2..].to_ascii_uppercase());
    }
    if let Some((base, exponent)) = number.split_once(['e', 'E']) {
        return format!("{}e{}", base.trim_end_matches('.'), exponent.trim_start_matches('+'));
    }
    number.to_owned()
}
