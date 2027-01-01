//! Texts and templates with values in them.

mod converting;
mod errors;
mod templates;

use std::collections::HashSet;

use crate::check::checker::Checker;
use crate::diagnostics::{Diagnostic, Kind};
use crate::program::{is_public, Ask, Expr, ExprKind, Piece, Spec};
use crate::source::Span;
use crate::syntax::tree::FormatPart;
use crate::types::{short, Type};

impl Checker {
    /// `f"..."`.
    pub fn formatted(&mut self, parts: &[FormatPart]) -> (ExprKind, Type) {
        let mut pieces = Vec::new();
        for part in parts {
            match part {
                FormatPart::Text(text) => pieces.push(Piece::Text(text.clone())),
                FormatPart::Value { value, debug, repr, spec } => {
                    if let Some(prefix) = debug {
                        pieces.push(Piece::Text(prefix.clone()));
                    }

                    let repr = *repr || debug.is_some() && spec.is_none();
                    let value = self.value(value);
                    let value = if repr { value } else { self.as_text(value) };
                    match repr {
                        true if value.ty == Type::None => {}
                        true => self.need_repr(&value),
                        false => self.need_text(&value),
                    }

                    let spec = self.spec(spec.as_deref().unwrap_or(""), &value, repr);
                    pieces.push(Piece::Value { value, spec: Box::new(spec) });
                }
            }
        }
        (ExprKind::Format(pieces), Type::Str)
    }

    /// Checks that a value can be written as text.
    pub fn need_text(&mut self, value: &Expr) {
        if value.ty.bare().template_item().is_some() {
            return self.template_not_text(value.span);
        }

        if let Type::Param(one) = &value.ty {
            if !one.can.text {
                let message = format!("nobody knows how a {} is written as text", one.name);
                let write = format!("[{}: Shown]", one.name);
                self.wrong_type(value.span, message, "say that it can", write);
            }
            return;
        }

        if value.ty == Type::None
            && matches!(value.kind, ExprKind::Local(_) | ExprKind::Part { .. })
        {
            return;
        }
        let is_error = matches!(&value.ty, Type::Class(name, _) if name.is_error);
        let is_told = matches!(value.ty, Type::Rust(_))
            && self.has_rust_trait(&value.ty, "std::fmt::Display");

        if is_error || is_told || matches!(value.ty, Type::Rust(_)) && value.ty.is_exception() {
            return;
        }
        if self.can_show(&value.ty) {
            return self.note_shown(&value.ty, value.span);
        }

        let message = format!("{} is not written as text", value.ty);
        let wrong = Diagnostic::new(Kind::Type, value.span, message);
        self.found.push(match &value.ty {
            Type::Class(..) => wrong.or("say how in its class", "def __repr__(self) -> str:"),
            _ => wrong,
        });
    }

    /// Whether a value of this type can be written as text. An error is raised, and not written.
    pub fn can_show(&self, ty: &Type) -> bool {
        self.shows(ty, false, &mut Vec::new())
    }

    /// The same, where the enums in `seen` are looked into already, and `errors` have one.
    pub(super) fn shows(&self, ty: &Type, errors: bool, seen: &mut Vec<String>) -> bool {
        match ty {
            Type::Maybe(inner) | Type::Own(inner) => self.shows(inner, errors, seen),
            Type::List(item) | Type::Set(item) => self.shows(item, errors, seen),
            Type::Tuple(parts) => {
                parts.iter().all(|part| *part == Type::None || self.shows(part, errors, seen))
            }
            Type::Sized(_) | Type::Distinct(..) | Type::Bytes => true,

            Type::Enum(one) if self.says(&one.name).repr || seen.contains(&one.name) => true,
            Type::Enum(one) => {
                seen.push(one.name.clone());
                let heads = self.variants.get(&one.name).into_iter().flatten();
                let mut parts = heads.flat_map(|(_, head)| &head.params);
                parts.all(|part| self.shows(&part.ty, errors, seen))
            }

            Type::Dict(key, value) => {
                self.shows(key, errors, seen) && self.shows(value, errors, seen)
            }
            Type::Class(name, _) if name.path == Type::TEMPLATE => false,
            Type::Class(name, _) if self.says(name).repr || seen.contains(&name.path) => true,
            Type::Class(name, _) => {
                seen.push(name.path.clone());

                let head = self.heads.get(&name.path);
                let generic_near =
                    name.contains("::") && head.is_some_and(|h| !h.generics.is_empty());
                let fields = head.into_iter().flat_map(|head| &head.params);
                let mut fields = fields.map(|one| (&one.name, self.inside(ty, &one.ty)));
                let is_shown = |(field, ty): (&String, Type)| {
                    (!generic_near || is_public(field) || !has_private_type(&ty))
                        && self.shows(&ty, errors, seen)
                };
                (errors || !name.is_error) && fields.all(is_shown)
            }

            Type::Param(one) => one.can.text,
            Type::Any(..) | Type::Iterator(_) | Type::Function(_) => false,
            ty => ty.has_text(),
        }
    }

    /// Records imported classes formatted via `crn::Repr` so their defining files emit `__crn_repr`.
    pub fn note_shown(&mut self, ty: &Type, span: Span) {
        self.asks(ty, Ask::Shown, span);
        self.note_shown_in(ty, &mut HashSet::new());
    }

    /// Notes what the classes with others above them hold. Whoever shows one of those above may show these.
    pub fn note_shown_families(&mut self) {
        let is_own = |one: &&String| !one.contains("::") && !self.errors.contains(*one);
        let below: Vec<String> = self.parents.keys().filter(is_own).cloned().collect();
        for name in below {
            let ty = self.own_type(&name);
            self.note_shown_in(&ty, &mut Default::default());
        }
    }

    /// Walks `ty` and records every reachable public class from another file without custom `__repr__`.
    fn note_shown_in(&mut self, ty: &Type, seen: &mut HashSet<String>) {
        match ty.held() {
            Type::Maybe(inner)
            | Type::List(inner)
            | Type::Set(inner)
            | Type::Distinct(_, inner) => {
                self.note_shown_in(inner, seen);
            }
            Type::Dict(key, value) => {
                self.note_shown_in(key, seen);
                self.note_shown_in(value, seen);
            }
            Type::Tuple(parts) => parts.iter().for_each(|part| self.note_shown_in(part, seen)),

            Type::Enum(one) if seen.insert(one.name.clone()) => {
                let heads = self.variants.get(&one.name).cloned().unwrap_or_default();
                let parts = heads.into_iter().flat_map(|(_, head)| head.params);
                parts.for_each(|part| self.note_shown_in(&part.ty, seen));
            }

            Type::Class(name, args) => {
                args.iter().for_each(|arg| self.note_shown_in(arg, seen));
                if !seen.insert(name.path.clone()) || self.says(name).repr {
                    return;
                }

                if name.contains("::") && is_public(short(name)) && !name.is_error {
                    self.repr_classes.insert(name.path.clone());
                }
                let fields: Vec<Type> = self
                    .heads
                    .get(&name.path)
                    .into_iter()
                    .flat_map(|head| &head.params)
                    .map(|one| self.inside(ty, &one.ty))
                    .collect();
                fields.iter().for_each(|field| self.note_shown_in(field, seen));
            }

            _ => {}
        }
    }

    /// What stands behind the `:` of a value. When it does not fit the value, that is said.
    fn spec(&mut self, written: &str, value: &Expr, repr: bool) -> Spec {
        let ty = if repr { &Type::Str } else { &value.ty };
        let spec = read(written);
        let is_right = match (&spec, ty) {
            (_, Type::Broken) => true,
            (None, _) => false,
            (Some(spec), ty) if ty.is_number() => !spec.has_zeros || spec.align.is_none(),
            (_, ty) if !ty.has_text() => written.is_empty(),
            (Some(spec), _) => {
                !spec.has_zeros && !spec.is_grouped && !spec.is_percent && spec.digits.is_none()
            }
        };

        if !is_right {
            let message = format!("`{written}` does not say how to write {ty}");
            let wrong = Diagnostic::new(Kind::Type, value.span, message);

            if !ty.has_text() {
                self.found.push(wrong.or("make a text of it first", "str(...)"));
                return Spec::default();
            }

            let wrong = match ty {
                Type::Int | Type::BigInt | Type::Float => {
                    wrong.or("two digits behind the point", ":.2f")
                }
                _ => wrong,
            };
            self.found.push(wrong.or("ten wide, to the right", ":>10"));
        }
        Spec { repr, ..spec.unwrap_or_default() }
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

/// Whether `ty` mentions a private class, enum, or distinct type.
fn has_private_type(ty: &Type) -> bool {
    ty.has(&|one| match one {
        Type::Class(name, _) => !is_public(short(name)),
        Type::Distinct(name, _) => !is_public(short(name)),
        Type::Enum(one) => !is_public(short(&one.name)),
        _ => false,
    })
}
