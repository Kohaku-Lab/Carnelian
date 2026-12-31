//! Functions.

use crate::backend::rust::docs::doc;
use crate::backend::rust::statements::block;
use crate::backend::rust::text::Rust;
use crate::form::rust::Function;

/// Writes a function that stands `deep` steps from the left edge.
pub fn function(out: &mut Rust, deep: usize, one: &Function) {
    let origin = Some(one.span);
    let head = head(one);
    doc(out, deep, "///", &one.doc, origin);

    if one.is_replaced {
        out.line(deep, "#[allow(unused_assignments)]", origin);
    }
    if one.is_spare {
        out.line(deep, "#[allow(dead_code)]", origin);
    }
    if one.has_upper {
        out.line(deep, "#[allow(non_snake_case)]", origin);
    }

    if one.has_lower_type {
        out.line(deep, "#[allow(non_camel_case_types)]", origin);
    }
    if one.is_test {
        out.line(deep, "#[cfg(test)]\n#[test]", origin);
    }

    if !one.decorators.is_empty() {
        return decorated(out, one);
    }
    if one.body.is_empty() && !is_entry(one) {
        return out.line(deep, &format!("{head} {{}}"), origin);
    }

    out.in_scope(&one.written, |out| {
        out.line(deep, &format!("{head} {{"), origin);

        if let Some((output, site)) = &one.producer {
            producer(out, deep + 1, one, output, site);
        } else if is_entry(one) {
            out.line(1, "crn::block_on(async {", origin);
            block(out, 2, &one.body);
            out.line(1, "})", origin);
        } else {
            block(out, deep + 1, &one.body);
        }
        out.line(deep, "}", origin);
    });
}

/// Writes the body of a function that gives an iterator, with its inputs moved into it.
fn producer(out: &mut Rust, deep: usize, one: &Function, output: &str, site: &str) {
    let origin = Some(one.span);
    let mut borrowed = Vec::new();
    if one.receiver.is_some() {
        out.line(deep, "let this = self.clone();", origin);
    }
    for param in &one.params {
        if param.ty.starts_with('&') {
            let name = &param.name;
            out.line(deep, &format!("let {name} = {name}.to_owned();"), origin);
            borrowed.push(name);
        }
    }

    let comment = "// Each await pauses after one item. No executor or background work.";
    out.line(deep, comment, origin);
    let head = format!("carnelian_std::Iterating::new({site:?}, move |{output}| async move {{");
    out.line(deep, &head, origin);
    for name in borrowed {
        out.line(deep + 1, &format!("let {name} = &{name};"), origin);
    }
    block(out, deep + 1, &one.body);
    out.line(deep, "})", origin);
}

/// The async entry point, called from synchronous Rust.
fn is_entry(one: &Function) -> bool {
    one.is_async && one.written == "main"
}

/// Writes the original body and a wrapper that is shared across calls.
fn decorated(out: &mut Rust, one: &Function) {
    let origin = Some(one.span);
    let ty = one.wrapped.as_deref().expect("a decorated function has a callback type");
    let names = one.params.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(", ");

    let mut body = Rust::default();
    body.in_scope(&one.written, |body| block(body, 2, &one.body));
    let original = free(one, &body.text, "original");
    let wrapped = free(one, &body.text, "WRAPPED");

    let start = format!("std::rc::Rc::new({original})");
    let start = format!("({start} as {ty})");

    let applied = one.decorators.iter().rev().fold(start, |f, mark| {
        let here = if mark.contains("::") { "" } else { "self::" };
        let borrow = "&";
        format!("{here}{mark}({borrow}{f})")
    });

    let original = Function { name: original, public: false, ..one.clone() };
    let mut wrapper = one.clone();
    wrapper.params.iter_mut().for_each(|p| p.mutable = false);

    out.line(0, &format!("{} {{", head(&wrapper)), origin);
    out.line(1, &format!("{} {{", head(&original)), origin);
    out.append(body);
    out.line(1, "}", origin);

    let call = free(one, "", "call");
    out.line(1, "std::thread_local! {", origin);
    out.line(2, &format!("static {wrapped}: {ty} = {applied};"), origin);
    out.line(1, "}", origin);
    out.line(1, &format!("{wrapped}.with(|{call}| {call}({names}))"), origin);

    out.line(0, "}", origin);
}

/// A local name distinct from the function, its arguments and the names used by its body.
fn free(one: &Function, body: &str, wanted: &str) -> String {
    let words = body.split(|c: char| !c.is_alphanumeric() && c != '_');
    let mut name = wanted.to_owned();
    while name == one.name
        || one.params.iter().any(|p| p.name == name)
        || words.clone().any(|word| word == name)
    {
        name.push('_');
    }
    name
}

/// The first line of a function, up to its brace.
pub fn head(one: &Function) -> String {
    let params = one.params.iter().map(|param| {
        let mut_word = if param.mutable && !one.body.is_empty() { "mut " } else { "" };
        format!("{mut_word}{}: {}", param.name, param.ty)
    });
    let params: Vec<String> = one.receiver.map(str::to_owned).into_iter().chain(params).collect();
    let gives = match &one.gives {
        Some(ty) => format!(" -> {ty}"),
        None => String::new(),
    };

    let extra = copy_bounds(&one.apart);
    let prefix = if one.is_async && !is_entry(one) { "async " } else { "" };
    format!(
        "{}{prefix}fn {}{}({}){gives}{extra}",
        public(one.public),
        one.name,
        one.generics,
        params.join(", ")
    )
}

/// Bounds on the open types copied by a method or function.
pub(super) fn copy_bounds(types: &[String]) -> String {
    let bounds =
        types.iter().map(|name| format!("{name}: carnelian_std::Apart")).collect::<Vec<_>>();
    if bounds.is_empty() {
        String::new()
    } else {
        format!(" where {}", bounds.join(", "))
    }
}

/// The word before something that other modules may use.
pub fn public(is_public: bool) -> &'static str {
    if is_public {
        "pub "
    } else {
        ""
    }
}
