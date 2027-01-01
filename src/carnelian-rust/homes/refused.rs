//! What is said where a word does not hold.

use crate::diagnostics::{Diagnostic, Edit, Kind};
use crate::homes::owners::Owner;
use crate::source::Span;
use crate::steps::{Body, Kept, Slot};
use crate::types::Type;

/// The source of a Rust iterator cannot change while borrowed.
pub fn walking(name: &str, span: Span) -> Diagnostic {
    let message = format!("the loop still looks into `{name}`");
    Diagnostic::new(Kind::Type, span, message)
        .or("change it after the loop", format!("{name} = ..."))
}

/// Another use of a name after it has handed over its value.
pub fn gone(name: &str, span: Span) -> Diagnostic {
    let message = format!("`{name}` may already have been given away");
    Diagnostic::new(Kind::Type, span, message)
        .or("give it a new value first", format!("{name} = ..."))
}

/// A call would take an object that belongs to the caller.
pub fn borrowed(name: &str, ty: &Type, span: Span) -> Diagnostic {
    let message = format!("`{name}` belongs to the caller and cannot be given away");
    Diagnostic::new(Kind::Type, span, message)
        .or("take it in the first line", format!("{name}: own {ty}"))
}

/// A method gives or keeps what it gets, which those who call the one above it cannot know.
pub fn unknown(span: Span) -> Diagnostic {
    let message =
        "this gives or keeps something that it gets, and the other file does not know that";
    Diagnostic::new(Kind::Type, span, message).or("use a copy", "clone(...)")
}

/// How the first line says that a parameter changes, and the edit for that.
fn said_first(given: &Kept, name: &str) -> (String, Option<Edit>) {
    let says = match name {
        "self" => "mutable self".to_owned(),
        _ => {
            let view = if given.is_view { "view " } else { "" };
            format!("mutable {name}: {view}{}", given.ty)
        }
    };

    let site = Span::new(given.site, given.site);
    let changes = vec![(site, "mutable ".to_owned())];

    // One that may be None cannot be `mutable`.
    let edit = (!matches!(given.ty, Type::Maybe(_))).then_some(Edit { changes, keeps: true });
    (says, edit)
}

/// Something changes that somebody else has, and the first line of the function does not say so.
pub fn changed(body: &Body, owner: &Owner, slot: Slot, span: Span) -> Diagnostic {
    let own = |name: &str| ("change one of your own", format!("own = clone({name})"));

    let param = match owner {
        Owner::Param(param) => *param,

        Owner::File(name) => {
            let message =
                format!("this is also `{name}`, a value of the whole file, which never changes");
            let (means, write) = own(name);
            return Diagnostic::new(Kind::Type, span, message).or(means, write);
        }
        Owner::View(name) => {
            let message = format!("`{name}` gives a `view`, which is only there to look at");
            let (means, write) = own(body.slots[slot].name.as_deref().unwrap_or("..."));
            return Diagnostic::new(Kind::Type, span, message).or(means, write);
        }
    };

    let given = &body.slots[param];
    let name = given.name.as_deref().unwrap_or_default();
    let alias = body.slots[slot].name.as_deref();
    let held = alias.is_some_and(|one| one.starts_with("with.held"));
    let changed = alias.filter(|_| slot != param && !held);
    let message = match changed {
        Some(changed) if changed != name => {
            format!("`{changed}` may be in `{name}`, which belongs to the caller, who would see the change")
        }
        _ => format!("`{name}` belongs to the caller, who would see the change"),
    };

    let (means, write) = own(changed.unwrap_or(name));
    let span = if held { Span::new(given.site, given.site + name.len()) } else { span };
    let wrong = Diagnostic::new(Kind::Type, span, message);
    let (says, edit) = said_first(given, name);
    let wrong = wrong.or("say so in the first line", says).edit(edit);
    if held || given.ty.has(&|one| matches!(one, Type::Iterator(_))) {
        wrong
    } else {
        wrong.or(means, write)
    }
}
