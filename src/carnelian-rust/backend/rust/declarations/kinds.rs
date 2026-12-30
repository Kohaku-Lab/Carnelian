//! What every kind of a class can do.

use std::collections::BTreeMap;

use crate::backend::rust::declarations::classes::apart;
use crate::backend::rust::declarations::functions::{head, public};
use crate::backend::rust::declarations::open::{copied, test_type};
use crate::backend::rust::text::Rust;
use crate::lower::forms::Kinds;
use crate::source::Span;

/// Writes the trait of a class of which the program says `any`, and that every kind of it has that.
pub fn kinds(
    out: &mut Rust,
    one: &Kinds,
    parents: Option<&BTreeMap<String, String>>,
    is_apart: bool,
) {
    let name = &one.name;

    if one.defines {
        let origin = Some(one.span);
        let word = public(one.public);
        let apart = if is_apart { format!(" + {name}Apart") } else { String::new() };
        let above: String = one.above.iter().map(|above| format!("{above} + ")).collect();
        out.line(0, &format!("\n/// What every kind of `{}` can do.", one.of), origin);
        let head_line =
            format!("{word}trait {name}: {above}std::fmt::Debug + {name}Copy{apart} + 'static {{");
        out.line(0, &head_line, origin);
        if parents.is_some() {
            test_type(out, None, one.span);
        }

        for (field, ty, _) in &one.fields {
            out.line(1, &format!("fn {field}(&self) -> {ty};"), origin);
        }
        for method in &one.methods {
            if method.has_upper {
                out.line(1, "#[allow(non_snake_case)]", Some(method.span));
            }
            out.line(1, &format!("{};", head(method)), Some(method.span));
        }

        out.line(0, "}", origin);
        copied(out, name, word, one.span);
        if is_apart {
            apart::of_any(out, name, word, one.span);
        }
    }

    for (kind, span) in &one.kinds {
        kind_of(out, one, (kind, *span), parents);
    }
}

/// Writes that one class is a kind of another.
fn kind_of(
    out: &mut Rust,
    one: &Kinds,
    (kind, span): (&str, Span),
    parents: Option<&BTreeMap<String, String>>,
) {
    let name = &one.name;
    out.line(0, &format!("\nimpl {name} for {kind} {{"), Some(span));
    if let Some(parents) = parents {
        test_type(out, Some((kind, parents)), span);
    }

    for (field, ty, is_plain) in &one.fields {
        let value = match (one.is_shared, is_plain) {
            (true, true) => format!("self.borrow().{field}"),
            (true, false) => format!("self.borrow().{field}.clone()"),
            (false, true) => format!("self.{field}"),
            (false, false) => format!("&self.{field}"),
        };
        out.line(1, &format!("fn {field}(&self) -> {ty} {{"), Some(span));
        out.line(2, &value, Some(span));
        out.line(1, "}", Some(span));
    }

    for method in &one.methods {
        out.line(1, &format!("{} {{", head(method)), Some(span));
        let params = method.params.iter().map(|param| format!(", {}", param.name));
        let params: String = params.collect();
        out.line(2, &format!("{kind}::{}(self{params})", method.name), Some(span));
        out.line(1, "}", Some(span));
    }
    out.line(0, "}", Some(span));
}
