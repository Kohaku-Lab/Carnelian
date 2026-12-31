//! What every kind of a class can do.

use std::collections::BTreeMap;

use crate::backend::rust::declarations::classes::apart;
use crate::backend::rust::declarations::functions::{head, public};
use crate::backend::rust::declarations::open::test_type;
use crate::backend::rust::text::Rust;
use crate::form::rust::{Kind, Kinds};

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
        let head_line = format!("{word}trait {name}: {above}std::fmt::Debug{apart} + 'static {{");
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
        if is_apart {
            apart::of_any(out, name, word, one.span);
        }
    }

    for kind in &one.kinds {
        kind_of(out, one, kind, parents);
    }
}

/// Writes that one class is a kind of another.
fn kind_of(out: &mut Rust, one: &Kinds, of: &Kind, parents: Option<&BTreeMap<String, String>>) {
    let (name, kind, span) = (&one.name, of.name.as_str(), of.span);
    out.line(0, &format!("\nimpl {name} for {kind} {{"), Some(span));
    if let Some(parents) = parents {
        test_type(out, Some((kind, parents)), span);
    }

    for ((field, ty, is_plain), path) in one.fields.iter().zip(&of.fields) {
        let value = match (one.is_shared, is_plain) {
            (true, true) => format!("self.borrow().{path}"),
            (true, false) => format!("self.borrow().{path}.clone()"),
            (false, true) => format!("self.{path}"),
            (false, false) => format!("&self.{path}"),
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
