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

    if one.body.is_empty() {
        return out.line(deep, &format!("{head} {{}}"), origin);
    }

    out.line(deep, &format!("{head} {{"), origin);
    block(out, deep + 1, &one.body);
    out.line(deep, "}", origin);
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
