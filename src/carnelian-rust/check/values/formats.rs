//! Texts with values in them.

use crate::check::checker::Checker;
use crate::diagnostics::{Diagnostic, Kind};
use crate::program::{Expr, ExprKind, Piece, Spec};
use crate::syntax::tree::FormatPart;
use crate::types::Type;

impl Checker {
    /// `f"..."`.
    pub fn formatted(&mut self, parts: &[FormatPart]) -> (ExprKind, Type) {
        let pieces = parts.iter().map(|part| match part {
            FormatPart::Text(text) => Piece::Text(text.clone()),
            FormatPart::Value { value, spec } => {
                let value = self.value(value);
                self.need_text(&value);
                let spec = self.spec(spec, &value);
                Piece::Value { value, spec }
            }
        });

        (ExprKind::Format(pieces.collect()), Type::Str)
    }

    /// Checks that a value can be written as text.
    pub fn need_text(&mut self, value: &Expr) {
        if !self.can_show(&value.ty) {
            let message = format!("{} is not written as text", value.ty);
            let wrong = Diagnostic::new(Kind::Type, value.span, message);
            self.found.push(match &value.ty {
                Type::Class(_) => wrong.or("write a field of it", "x.message"),
                _ => wrong,
            });
        }
    }

    /// Whether a value of this type can be written as text. An error is raised, and not written.
    fn can_show(&self, ty: &Type) -> bool {
        match ty {
            Type::Maybe(inner) => self.can_show(inner),
            Type::List(item) => self.can_show(item),
            Type::Dict(_, value) => self.can_show(value),
            Type::Class(name) => !self.errors.contains(name),
            ty => ty.has_text(),
        }
    }

    /// What stands behind the `:` of a value. When it does not fit the value, that is said.
    fn spec(&mut self, written: &str, value: &Expr) -> Spec {
        let spec = read(written);
        let is_right = match (&spec, &value.ty) {
            (_, Type::Broken) => true,
            (None, _) => false,
            (Some(spec), Type::Int | Type::Float) => !spec.has_zeros || spec.align.is_none(),
            (_, ty) if ty.can_change() || *ty.bare() != *ty => written.is_empty(),
            (Some(spec), _) => {
                !spec.has_zeros && !spec.is_grouped && !spec.is_percent && spec.digits.is_none()
            }
        };

        if !is_right {
            let message = format!("`{written}` does not say how to write {}", value.ty);
            let wrong = Diagnostic::new(Kind::Type, value.span, message);
            if value.ty.can_change() || *value.ty.bare() != value.ty {
                self.found.push(wrong.or("make a text of it first", "str(...)"));
                return Spec::default();
            }

            let wrong = wrong.or("two digits behind the point", ":.2f");
            self.found.push(wrong.or("ten wide, to the right", ":>10"));
        }
        spec.unwrap_or_default()
    }
}

/// Reads `[[fill]align][0][width][,][.digits][f|d|%]`.
fn read(written: &str) -> Option<Spec> {
    let mut spec = Spec::default();
    let mut rest = read_width(written, &mut spec)?;

    if let Some(after) = rest.strip_prefix(',') {
        spec.is_grouped = true;
        rest = after;
    }

    // The digits behind the point, and what kind of number it is.
    let mut kind = rest;
    if let Some(after) = rest.strip_prefix('.') {
        let (digits, end) = after.split_at(count_digits(after));
        spec.digits = Some(digits.parse().ok().filter(|digits| *digits < 100)?);
        kind = end;
    }

    match (kind, spec.digits) {
        ("%", _) => {
            spec.is_percent = true;
            spec.digits = spec.digits.or(Some(6));
        }
        ("f", _) => spec.digits = spec.digits.or(Some(6)),
        ("" | "d", None) => {}
        _ => return None,
    }

    (!spec.has_zeros || !spec.is_grouped).then_some(spec)
}

/// Reads what fills up the width, on which side, and the width. Gives what stands behind that.
fn read_width<'a>(written: &'a str, spec: &mut Spec) -> Option<&'a str> {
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

    if let Some(after) = rest.strip_prefix('0') {
        spec.has_zeros = true;
        rest = after;
    }
    let (width, rest) = rest.split_at(count_digits(rest));
    if !width.is_empty() {
        spec.width = width.parse().ok().filter(|width| *width < 1000)?;
    }
    Some(rest)
}

/// How many digits a text begins with.
fn count_digits(text: &str) -> usize {
    text.len() - text.trim_start_matches(|one: char| one.is_ascii_digit()).len()
}
