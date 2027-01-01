//! The alignment, sign, width, precision and notation of one field.

use super::sizes;
use crate::program::Spec;

/// Reads the format after the colon. `{}` stands for a computed size.
pub(super) fn read(written: &str) -> Option<Spec> {
    let mut spec = Spec::default();
    let mut rest = width(written, &mut spec)?;
    if let Some(after) = rest.strip_prefix(',') {
        spec.is_grouped = true;
        rest = after;
    }
    if let Some(after) = rest.strip_prefix('.') {
        let (digits, end) = sizes::size(after, 100, &mut spec.takes_digits)?;
        spec.digits = Some(digits);
        rest = end;
    }

    match (rest, spec.digits) {
        ("x" | "X" | "o" | "b", None) if !spec.is_grouped => spec.radix = rest.chars().next(),
        ("e" | "E" | "g" | "G", _) => {
            spec.exponent = rest.chars().next();
            spec.digits = spec.digits.or(Some(6));
        }
        ("f" | "%", _) if !spec.alternate => {
            spec.is_percent = rest == "%";
            spec.digits = spec.digits.or(Some(6));
        }
        ("" | "d", None) if !spec.alternate => {}
        _ => return None,
    }
    (!spec.has_zeros || !spec.is_grouped).then_some(spec)
}

/// Whether only the alignment, fill and width are given.
pub(super) fn is_text(spec: &Spec) -> bool {
    !spec.has_zeros
        && !spec.is_grouped
        && !spec.is_percent
        && spec.digits.is_none()
        && spec.sign.is_none()
        && !spec.alternate
        && spec.radix.is_none()
}

/// The field up to and including the width.
fn width<'a>(written: &'a str, spec: &mut Spec) -> Option<&'a str> {
    let mut rest = written;
    let letters: Vec<char> = rest.chars().take(2).collect();
    let is_align = |at: usize| letters.get(at).is_some_and(|one| "<>^".contains(*one));
    if is_align(1) {
        (spec.fill, spec.align) = (Some(letters[0]), Some(letters[1]));
        rest = &rest[letters[0].len_utf8() + 1..];
    } else if is_align(0) {
        spec.align = Some(letters[0]);
        rest = &rest[1..];
    }

    if rest.starts_with(['+', '-', ' ']) {
        spec.sign = rest.chars().next();
        rest = &rest[1..];
    }
    if let Some(after) = rest.strip_prefix('#') {
        spec.alternate = true;
        rest = after;
    }
    if let Some(after) = rest.strip_prefix('0') {
        spec.has_zeros = true;
        rest = after;
    }

    if rest.starts_with('{') || rest.starts_with(|one: char| one.is_ascii_digit()) {
        (spec.width, rest) = sizes::size(rest, 1000, &mut spec.takes_width)?;
    }
    Some(rest)
}
