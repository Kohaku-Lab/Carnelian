//! Traits, and what has them.

use std::collections::BTreeMap;

use crate::backend::rust::declarations::functions::{function, head, public};
use crate::backend::rust::docs::doc;
use crate::backend::rust::text::Rust;
use crate::lower::forms::{Abilities, Added, Contract, Function, Kinds};
use crate::lower::{copy_name, is_lower_type};
use crate::source::Span;

/// Writes a trait.
pub fn contract(out: &mut Rust, one: &Contract, tests_types: bool) {
    let origin = Some(one.span);
    doc(out, 0, "///", &one.doc, origin);
    let (word, name) = (public(one.public), &one.name);
    let above = match one.has_any {
        true => format!("std::fmt::Debug + {name}Copy + 'static"),
        false => "Clone + std::fmt::Debug + 'static".to_owned(),
    };

    if one.public && one.needed.iter().chain(&one.methods).any(|m| m.is_async) {
        out.line(0, "#[allow(async_fn_in_trait)]", origin);
    }
    if is_lower_type(name) {
        out.line(0, "#[allow(non_camel_case_types)]", origin);
    }

    out.line(0, &format!("{word}trait {name}: {above} {{"), origin);
    if tests_types {
        test_type(out, None, one.span);
    }

    for method in &one.needed {
        doc(out, 1, "///", &method.doc, Some(method.span));
        if method.has_upper {
            out.line(1, "#[allow(non_snake_case)]", Some(method.span));
        }
        if method.has_lower_type {
            out.line(1, "#[allow(non_camel_case_types)]", Some(method.span));
        }
        out.line(1, &format!("{};", head(method)), Some(method.span));
    }

    for (at, method) in one.methods.iter().enumerate() {
        if at > 0 || !one.needed.is_empty() {
            out.line(0, "", None);
        }
        function(out, 1, method);
    }
    out.line(0, "}", origin);

    if one.has_any {
        copied(out, name, word, one.span);
    }
}

/// Writes the methods that a type gets which is not of this file, and the trait that they need for that.
pub fn added(out: &mut Rust, one: &Added) {
    let origin = Some(one.span);
    if one.is_own {
        out.line(0, &format!("\n/// What this file adds to `{}`.", one.of), origin);
        out.line(0, &format!("trait {} {{", one.name), origin);
        for method in &one.methods {
            if method.has_upper {
                out.line(1, "#[allow(non_snake_case)]", Some(method.span));
            }
            out.line(1, &format!("{};", head(method)), Some(method.span));
        }
        out.line(0, "}", origin);
    }

    out.line(0, &format!("\nimpl {} for {} {{", one.name, one.of), origin);
    methods(out, &one.methods);
    out.line(0, "}", origin);
}

/// Writes the trait of a class of which the program says `any`, and that every kind of it has that.
pub fn kinds(out: &mut Rust, one: &Kinds, parents: Option<&BTreeMap<String, String>>) {
    let name = &one.name;
    if one.defines {
        let origin = Some(one.span);
        let word = public(one.public);
        let above: String = one.above.iter().map(|above| format!("{above} + ")).collect();
        out.line(0, &format!("\n/// What every kind of `{}` can do.", one.of), origin);
        let head_line =
            format!("{word}trait {name}: {above}std::fmt::Debug + {name}Copy + 'static {{");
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
    }

    for (kind, span) in &one.kinds {
        out.line(0, &format!("\nimpl {name} for {kind} {{"), Some(*span));
        if let Some(parents) = parents {
            test_type(out, Some((kind, parents)), *span);
        }

        for (field, ty, is_plain) in &one.fields {
            let sign = if *is_plain { "" } else { "&" };
            out.line(1, &format!("fn {field}(&self) -> {ty} {{"), Some(*span));
            out.line(2, &format!("{sign}self.{field}"), Some(*span));
            out.line(1, "}", Some(*span));
        }

        for method in &one.methods {
            out.line(1, &format!("{} {{", head(method)), Some(*span));
            let params = method.params.iter().map(|param| format!(", {}", param.name));
            let params: String = params.collect();
            out.line(2, &format!("{kind}::{}(self{params})", method.name), Some(*span));
            out.line(1, "}", Some(*span));
        }
        out.line(0, "}", Some(*span));
    }
}

/// Tests the concrete type of an object and all ancestors of a subclass.
fn test_type(out: &mut Rust, class: Option<(&str, &BTreeMap<String, String>)>, span: Span) {
    let mut answer = "ty == std::any::TypeId::of::<Self>()".to_owned();
    if let Some((name, parents)) = class {
        let Some(parent) = parents.get(name) else { return };
        for ancestor in std::iter::successors(Some(parent), |name| parents.get(*name)) {
            answer += &format!("\n    || ty == std::any::TypeId::of::<{ancestor}>()");
        }
    }

    let origin = Some(span);
    out.line(1, "#[doc(hidden)]", origin);
    out.line(1, "fn __crn_is(&self, ty: std::any::TypeId) -> bool {", origin);
    out.line(2, &answer, origin);
    out.line(1, "}", origin);
}

/// Writes how a `Box` of any that has a trait is copied: each one knows how to copy itself.
fn copied(out: &mut Rust, name: &str, word: &str, span: Span) {
    let method = copy_name(name);
    let allow = if is_lower_type(name) { "#[allow(non_camel_case_types)]\n" } else { "" };
    out.line(0, "", None);
    let text = format!(
        "\
/// Lets a `Box` of any `{name}` be copied.
{allow}{word}trait {name}Copy {{
    fn {method}(&self) -> Box<dyn {name}>;
}}

impl<T: {name} + Clone> {name}Copy for T {{
    fn {method}(&self) -> Box<dyn {name}> {{
        Box::new(self.clone())
    }}
}}

impl Clone for Box<dyn {name}> {{
    fn clone(&self) -> Self {{
        self.as_ref().{method}()
    }}
}}"
    );
    out.line(0, &text, Some(span));
}

/// Writes the order of a type that says which of two comes first.
fn ordered(out: &mut Rust, one: &Abilities, read: &str) {
    let text = format!(
        "\
impl PartialOrd for {} {{
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {{
        Some(match (self.is_less({read}other), other.is_less({read}self)) {{
            (true, _) => std::cmp::Ordering::Less,
            (_, true) => std::cmp::Ordering::Greater,
            _ => std::cmp::Ordering::Equal,
        }})
    }}

    fn lt(&self, other: &Self) -> bool {{
        self.is_less({read}other)
    }}

    fn gt(&self, other: &Self) -> bool {{
        other.is_less({read}self)
    }}",
        one.name
    );
    out.line(0, "", None);
    out.line(0, &text, Some(one.span));

    // What `<=` and `>=` do for a type that says so itself.
    let more = [
        ("fn le(&self, other: &Self) -> bool {", format!("self.is_at_most({read}other)")),
        ("fn ge(&self, other: &Self) -> bool {", format!("other.is_at_most({read}self)")),
    ];
    for (head, line) in more.into_iter().filter(|_| one.says_at_most) {
        out.line(0, "", None);
        out.line(1, head, Some(one.span));
        out.line(2, &line, Some(one.span));
        out.line(1, "}", Some(one.span));
    }
    out.line(0, "}", Some(one.span));
}

/// Writes that a type has a trait of one method, which has a head and one line.
fn one_method(out: &mut Rust, one: &Abilities, of: &str, [head, line]: [&str; 2]) {
    let origin = Some(one.span);
    out.line(0, &format!("\nimpl{} {of} for {}{} {{", one.generics, one.name, one.args), origin);
    out.line(1, head, origin);
    out.line(2, line, origin);
    out.line(1, "}", origin);
    out.line(0, "}", origin);
}

/// Writes the methods of a type that belong to traits, and what Rust knows by names of its own.
pub fn abilities(
    out: &mut Rust,
    one: &Abilities,
    is_open_text: bool,
    parents: Option<&BTreeMap<String, String>>,
) {
    let origin = Some(one.span);
    for (of, all) in &one.contracts {
        let path = of.strip_prefix("::").unwrap_or(of);
        out.line(0, &format!("\nimpl {path} for {} {{", one.name), origin);
        if let Some(parents) = parents.filter(|_| !of.starts_with("::")) {
            test_type(out, Some((&one.name, parents)), one.span);
        }
        methods(out, all);
        out.line(0, "}", origin);
    }

    let mut has = |of: &str, lines: [&str; 2]| one_method(out, one, of, lines);

    let read = if one.is_plain { "*" } else { "" };
    if one.says_equal {
        let call = format!("self.equals({read}other)");
        has("PartialEq", ["fn eq(&self, other: &Self) -> bool {", &call]);
    }
    if one.says_hash {
        out.line(0, &format!("\nimpl Eq for {} {{}}", one.name), origin);
        let head = "fn hash<H: std::hash::Hasher>(&self, state: &mut H) {";
        one_method(out, one, "std::hash::Hash", [head, "state.write_i64(self.hashed());"]);
    }

    if one.says_less {
        ordered(out, one, read);
    }
    let mut has = |of: &str, lines: [&str; 2]| one_method(out, one, of, lines);
    if one.says_text && !one.is_error {
        let head = "fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {";
        has("std::fmt::Display", [head, "out.write_str(&self.text())"]);
    }

    if is_open_text {
        shown_impl(out, one);
    }
}

/// Writes `impl crn::Shown` for a non-generic type when the file prints generic or union values.
pub fn shown_impl(out: &mut Rust, one: &Abilities) {
    if !one.generics.is_empty() {
        return;
    }
    if one.says_text {
        let lines = ["fn shown(&self) -> String {", "self.text()"];
        one_method(out, one, "crn::Shown", lines);
    } else {
        out.line(0, &format!("\nimpl crn::Shown for {} {{}}", one.name), Some(one.span));
    }
}

/// Writes methods with a line between them.
pub fn methods(out: &mut Rust, all: &[Function]) {
    for (at, method) in all.iter().enumerate() {
        if at > 0 {
            out.line(0, "", None);
        }
        function(out, 1, method);
    }
}
