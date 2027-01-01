//! Errors in the place of one above them. What all of them do alike is in `carnelian-std`.

use crate::backend::rust::declarations::{head, public};
use crate::backend::rust::text::Rust;
use crate::form::rust::{ErrorAbove, Function, Struct};
use crate::program::Needs;

/// Writes what those do that are a kind of an error, and of which error this one is a kind.
pub fn kinds(out: &mut Rust, one: &Struct, needs: &Needs) {
    if one.error.is_open {
        family(out, one, needs);
    }
    if let Some(above) = &one.error.above {
        kind(out, one, above, needs);
    }
}

/// The list for an error that others are a kind of.
fn family(out: &mut Rust, one: &Struct, needs: &Needs) {
    let origin = Some(one.span);
    let (public, name, error) = (public(one.public), &one.name, &one.error);
    let words = words(one, needs, error.in_python.map(|_| "python"), error.is_caused);

    out.line(0, "\ncarnelian_std::error_family! {", origin);
    out.line(1, &format!("{public}{name} [{}] = {}: {words};", error.slot, error.kind), origin);
    asked(out, &error.asked);
    out.line(0, "}", origin);
}

/// The list for an error that is a kind of another one.
fn kind(out: &mut Rust, one: &Struct, above: &ErrorAbove, needs: &Needs) {
    let origin = Some(one.span);
    let python = one.error.in_python.map(|is_there| if is_there { "exported" } else { "python" });
    let words = words(one, needs, python, one.error.through_parent);
    let slot = if one.error.is_open { format!(" [{}]", one.error.slot) } else { String::new() };
    let others: String = above.others.iter().map(|other| format!(", {other}")).collect();

    let fields = match above.fields.as_slice() {
        [] => "{}".to_owned(),
        fields => format!("{{ {} }}", fields.join(", ")),
    };

    out.line(0, "\ncarnelian_std::error_kind! {", origin);
    out.line(1, &format!("{}{slot} {:?}: {words};", one.name, one.error.written), origin);
    out.line(1, &format!("in {} = {} {fields}{others};", above.ty, above.kind), origin);
    asked(out, &above.asked);
    out.line(0, "}", origin);
}

/// What the program needs of a family.
fn words(one: &Struct, needs: &Needs, python: Option<&'static str>, replace: bool) -> String {
    let sends = (!one.local_cause).then_some("sends");
    let history = if one.local_cause { "local_history" } else { "history" };
    let history = needs.contexts.then_some(history);

    // What `repr` gives, and how it is copied.
    let says = one.error.says;
    let copies = if one.is_copied { "copies" } else { "kept" };
    let copies = one.error.is_copied.then_some(copies);

    let replace = replace.then_some(if one.local_cause { "local_cause" } else { "cause" });
    let all = [sends, history, says, copies, python, replace];
    all.into_iter().flatten().collect::<Vec<_>>().join(", ")
}

/// The methods that the error in the place of another one does, by whether they change it.
fn asked(out: &mut Rust, all: &[Function]) {
    for (word, receiver) in [("looks", "&self"), ("changes", "&mut self")] {
        let mut some = all.iter().filter(|one| one.receiver == Some(receiver)).peekable();
        if some.peek().is_none() {
            continue;
        }

        out.line(1, &format!("{word} {{"), None);
        for method in some {
            let of = Function { public: false, body: Vec::new(), ..method.clone() };
            out.line(2, &format!("{};", head(&of)), Some(method.span));
        }
        out.line(1, "}", None);
    }
}
