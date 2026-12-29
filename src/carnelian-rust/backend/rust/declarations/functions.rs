//! Functions.

use crate::backend::rust::docs::doc;
use crate::backend::rust::statements::block;
use crate::backend::rust::text::Rust;
use crate::lower::forms::Function;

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
    if one.is_test {
        out.line(deep, "#[cfg(test)]\n#[test]", origin);
    }

    if !one.decorators.is_empty() {
        return decorated(out, one);
    }
    if one.body.is_empty() {
        return out.line(deep, &format!("{head} {{}}"), origin);
    }

    out.line(deep, &format!("{head} {{"), origin);
    block(out, deep + 1, &one.body);
    out.line(deep, "}", origin);
}

/// Writes the original body and a wrapper that is shared across calls.
fn decorated(out: &mut Rust, one: &Function) {
    let origin = Some(one.span);
    let params = one.params.iter().map(|p| p.ty.as_str()).collect::<Vec<_>>().join(", ");
    let result = one.gives.as_ref().map_or(String::new(), |ty| format!(" -> {ty}"));
    let ty = format!("std::sync::Arc<dyn Fn({params}){result} + Send + Sync>");
    let names = one.params.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(", ");

    let original = format!("__crn_original_{}", one.span.start);
    let wrapped = format!("__CRN_WRAPPED_{}", one.span.start);
    let start = format!("std::sync::Arc::new({original})");
    let applied = one.decorators.iter().rev().fold(start, |f, mark| format!("self::{mark}({f})"));
    let original = Function { name: original, public: false, ..one.clone() };

    out.line(0, &format!("{} {{", head(one)), origin);
    out.line(1, &format!("{} {{", head(&original)), origin);
    block(out, 2, &one.body);
    out.line(1, "}", origin);

    let lock = "std::sync::LazyLock";
    out.line(1, &format!("static {wrapped}: {lock}<{ty}> = {lock}::new(|| {applied});"), origin);
    out.line(1, &format!("{wrapped}({names})"), origin);
    out.line(0, "}", origin);
}

/// The first line of a function, up to its brace.
pub fn head(one: &Function) -> String {
    let params = one.params.iter().map(|param| format!("{}: {}", param.name, param.ty));
    let params: Vec<String> = one.receiver.map(str::to_owned).into_iter().chain(params).collect();
    let gives = match &one.gives {
        Some(ty) => format!(" -> {ty}"),
        None => String::new(),
    };

    format!("{}fn {}{}({}){gives}", public(one.public), one.name, one.generics, params.join(", "))
}

/// The word before something that other modules may use.
pub fn public(is_public: bool) -> &'static str {
    if is_public {
        "pub "
    } else {
        ""
    }
}
