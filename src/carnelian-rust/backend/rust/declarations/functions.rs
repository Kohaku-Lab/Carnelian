//! Functions.

use crate::backend::rust::docs::doc;
use crate::backend::rust::statements::block;
use crate::backend::rust::text::Rust;
use crate::lower::forms::Function;
use crate::program::by_steps;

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
        if is_entry(one) {
            out.line(1, "crn::block_on(async {", origin);
            block(out, 2, &one.body);
            out.line(1, "})", origin);
        } else {
            block(out, deep + 1, &one.body);
        }
        out.line(deep, "}", origin);
    });
}

/// The async entry point, called from synchronous Rust.
fn is_entry(one: &Function) -> bool {
    one.is_async && one.written == "main"
}

/// Writes the original body and a wrapper that is shared across calls.
fn decorated(out: &mut Rust, one: &Function) {
    let origin = Some(one.span);
    let params = one.params.iter().map(|p| p.ty.as_str()).collect::<Vec<_>>().join(", ");
    let result = one.gives.as_ref().map_or(String::new(), |ty| format!(" -> {ty}"));
    let signature = format!("dyn Fn({params}){result}");
    let names = one.params.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(", ");

    let mut body = Rust::default();
    body.in_scope(&one.written, |body| block(body, 2, &one.body));
    let original = free(one, &body.text, "original");
    let wrapped = free(one, &body.text, "WRAPPED");

    let pointer = if by_steps() { "std::rc::Rc" } else { "std::sync::Arc" };
    let ty = if by_steps() {
        format!("{pointer}<{signature}>")
    } else {
        format!("{pointer}<{signature} + Send + Sync>")
    };
    let start = format!("{pointer}::new({original})");
    let start = if by_steps() { format!("({start} as {ty})") } else { start };

    let applied = one.decorators.iter().rev().fold(start, |f, mark| {
        let here = if mark.contains("::") { "" } else { "self::" };
        let borrow = if by_steps() { "&" } else { "" };
        format!("{here}{mark}({borrow}{f})")
    });

    let original = Function { name: original, public: false, ..one.clone() };
    let mut wrapper = one.clone();
    wrapper.params.iter_mut().for_each(|p| p.mutable = false);

    out.line(0, &format!("{} {{", head(&wrapper)), origin);
    out.line(1, &format!("{} {{", head(&original)), origin);
    out.append(body);
    out.line(1, "}", origin);

    if by_steps() {
        let call = free(one, "", "call");
        out.line(1, "std::thread_local! {", origin);
        out.line(2, &format!("static {wrapped}: {ty} = {applied};"), origin);
        out.line(1, "}", origin);
        out.line(1, &format!("{wrapped}.with(|{call}| {call}({names}))"), origin);
    } else {
        let lock = "std::sync::LazyLock";
        out.line(1, &format!("\nstatic {wrapped}: {lock}<{ty}> ="), origin);
        out.line(2, &format!("{lock}::new(|| {applied});"), origin);
        out.line(1, &format!("{wrapped}({names})"), origin);
    }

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
