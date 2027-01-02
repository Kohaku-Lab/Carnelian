//! Traits, and what has them.

use std::collections::BTreeMap;

use crate::backend::rust::declarations::functions::{function, head, public};
use crate::backend::rust::docs::doc;
use crate::backend::rust::text::Rust;
use crate::form::rust::{Abilities, Added, Contract, Function, Module, Struct};
use crate::layout::{allow_type, implementing, is_lower_type, PARTS};
use crate::source::Span;

/// Writes a trait.
pub fn contract(out: &mut Rust, one: &Contract, tests_types: bool, is_apart: bool) {
    let origin = Some(one.span);
    doc(out, 0, "///", &one.doc, origin);
    let (word, name) = (public(one.public), &one.name);
    if let Some(path) = one.runtime {
        out.line(0, &format!("{word}use {path};"), origin);
        return;
    }
    let apart = if is_apart { format!(" + {name}Apart") } else { String::new() };
    let above = match one.has_any {
        true => format!("std::fmt::Debug{apart} + 'static"),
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

    if one.has_any && is_apart {
        super::classes::apart::of_any(out, name, word, one.span);
    }
}

/// Writes the methods that a type gets which is not of this file, and the trait that they need for that.
pub fn added(out: &mut Rust, one: &Added) {
    let origin = Some(one.span);

    if one.is_own {
        out.line(0, &format!("\n/// What this file adds to `{}`.", one.of), origin);
        out.attribute(0, allow_type(&one.name), origin);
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

/// Tests the concrete type of an object and all ancestors of a subclass.
pub(super) fn test_type(
    out: &mut Rust,
    class: Option<(&str, &BTreeMap<String, String>)>,
    span: Span,
) {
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

/// The type parameters for a trait that only a type with `==` can have. Where the program does not say when two are
/// equal, their fields do.
fn compared_generics(one: &Abilities) -> String {
    let derived = || one.generics.replace(": Clone", ": Clone + PartialEq");
    match one.says_equal {
        true => one.generics.clone(),
        false => one.equal_bounds.clone().unwrap_or_else(derived),
    }
}

/// Writes the order of a type that says which of two comes first.
fn ordered(out: &mut Rust, one: &Abilities) {
    let less = one.compared("is_less", "self", "other");

    let of = implementing(&compared_generics(one), &of_type(one, "PartialOrd"));

    let text = format!(
        "\
{of}
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {{
        Some(if self == other {{
            std::cmp::Ordering::Equal
        }} else if {less} {{
            std::cmp::Ordering::Less
        }} else {{
            std::cmp::Ordering::Greater
        }})
    }}

    fn lt(&self, other: &Self) -> bool {{
        {less}
    }}

    fn gt(&self, other: &Self) -> bool {{
        {}
    }}",
        one.compared("is_less", "other", "self"),
    );
    out.line(0, "", None);
    out.line(0, &text, Some(one.span));

    // What `<=` and `>=` do for a type that says so itself.
    let more = [
        ("fn le(&self, other: &Self) -> bool {", one.compared("is_at_most", "self", "other")),
        ("fn ge(&self, other: &Self) -> bool {", one.compared("is_at_most", "other", "self")),
    ];

    for (head, line) in more.into_iter().filter(|_| one.says_at_most) {
        out.line(0, "", None);
        out.line(1, head, Some(one.span));
        out.line(2, &line, Some(one.span));
        out.line(1, "}", Some(one.span));
    }
    out.line(0, "}", Some(one.span));
}

/// `Trait for Type<T> {`, with what has to hold for a comparison.
fn of_type(one: &Abilities, of: &str) -> String {
    let bounds = match of {
        "PartialEq" | "Eq" | "PartialOrd" => super::functions::copy_bounds(&one.equal_apart),
        _ => String::new(),
    };
    format!("{of} for {}{}{bounds} {{", one.name, one.args)
}

/// Writes that a type has a trait of one method, which has a head and one line.
fn one_method(out: &mut Rust, one: &Abilities, of: &str, [head, line]: [&str; 2]) {
    let origin = Some(one.span);
    let of = of_type(one, of);
    out.line(0, &format!("\n{}", implementing(&one.generics, &of)), origin);

    out.line(1, head, origin);
    out.line(2, line, origin);
    out.line(1, "}", origin);
    out.line(0, "}", origin);
}

/// Writes when two objects without a handle are equal, such as two fields that somebody owns.
pub fn equal_in_place(out: &mut Rust, one: &Abilities, data: &str) {
    let data = Abilities { name: data.to_owned(), ..one.clone() };
    let lent = |name: &str| format!("&carnelian_std::own::Lent::new({name})");
    let call = format!("Self::equals({}, {})", lent("self"), lent("other"));
    one_method(out, &data, "PartialEq", ["fn eq(&self, other: &Self) -> bool {", &call]);
}

/// Writes the methods of a type that belong to traits, and what Rust knows by names of its own.
pub fn abilities(
    out: &mut Rust,
    one: &Abilities,
    class: Option<&Struct>,
    is_open_text: bool,
    parents: Option<&BTreeMap<String, String>>,
) {
    let origin = Some(one.span);

    for (of, all) in &one.contracts {
        let path = of.strip_prefix("::").unwrap_or(of);
        let head = implementing(&one.generics, &of_type(one, path));
        out.line(0, &format!("\n{head}"), origin);
        if let Some(parents) = parents.filter(|_| !of.starts_with("::")) {
            test_type(out, Some((&one.name, parents)), one.span);
        }
        method_lines(out, all, class);
        out.line(0, "}", origin);
    }

    let mut has = |of: &str, lines: [&str; 2]| one_method(out, one, of, lines);

    if one.says_equal {
        let same = one.place.map(|place| format!("{place}(&self.0) == {place}(&other.0) || "));
        let asks = one.compared("equals", "self", "other");
        let call = format!("{}{asks}", same.unwrap_or_default());
        has("PartialEq", ["fn eq(&self, other: &Self) -> bool {", &call]);
    }

    if one.says_hash {
        if !one.is_kin {
            let head = implementing(&compared_generics(one), &of_type(one, "Eq"));
            out.line(0, &format!("\n{head}}}"), origin);
        }
        let head = "fn hash<H: std::hash::Hasher>(&self, state: &mut H) {";
        one_method(out, one, "std::hash::Hash", [head, "state.write_i64(self.hashed());"]);
    }

    if one.says_less {
        ordered(out, one);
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
    method_lines(out, all, None);
}

/// Concrete implementations can also take an object that lives in an owned slot.
fn method_lines(out: &mut Rust, all: &[Function], class: Option<&Struct>) {
    for (at, method) in all.iter().enumerate() {
        if at > 0 {
            out.line(0, "", None);
        }
        if let Some(class) = class.filter(|_| method.anywhere.is_some()) {
            super::classes::passes_on(out, class, method);
        } else {
            function(out, 1, method);
        }
    }
}

/// Brings the traits into the file whose methods it calls in `text`.
pub fn traits(out: &mut Rust, module: &Module, text: &str) {
    let looks = [".borrow()", ".borrow_mut()", ".trail()"].iter().any(|call| text.contains(call));
    let is_called = |one: &&String| looks || *one != PARTS;

    for (at, one) in module.uses.iter().filter(is_called).enumerate() {
        if at == 0 {
            out.line(0, "", None);
        }

        // The cell of a pointer has methods of the same names.
        if one == PARTS {
            out.line(0, "#[allow(unused_imports)]", None);
        }
        out.line(0, &format!("use {one} as _;"), None);
    }
}
