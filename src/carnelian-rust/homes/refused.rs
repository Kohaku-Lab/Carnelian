//! What is said where a word does not hold.

use crate::diagnostics::{Diagnostic, Kind};
use crate::homes::owners::{Owner, Stored};
use crate::source::{SourceFile, Span};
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

/// Adds how the first line says that a parameter changes, with the edit for that.
fn said_first(wrong: Diagnostic, body: &Body, given: &Kept, name: &str) -> Diagnostic {
    if given.lambda {
        let site = Span::new(given.site, given.site);
        return wrong
            .or("say so in the lambda", format!("lambda mutable {name}: ..."))
            .same(site, "mutable ");
    }

    // Of these only one that is there can be changed for the caller.
    if given.ty.hides_changes() {
        let says = format!("mutable {name}: {}", given.ty.bare());
        return wrong.or("ask for it before the call", says);
    }

    let view = if given.is_view { "view " } else { "" };
    let says = match name {
        "self" => "mutable self".to_owned(),
        _ => format!("mutable {name}: {view}{}", given.ty),
    };

    // A name that gets another value cannot be `mutable`. One that is a `view` has a second slot anyway.
    let is_again =
        |one: &Kept| one.given.is_none() && one.site == given.site && one.name == given.name;
    if !given.is_view && body.slots.iter().any(is_again) {
        let wrong = wrong.or("give it another name first", given.ty.renamed(name));
        return wrong.or("then say so in the first line", says);
    }
    let site = Span::new(given.site, given.site);
    wrong.or("say so in the first line", says).same(site, "mutable ")
}

/// A source name that is actually written on the indicated line, not a generated temporary.
fn copy_site<'a>((file, source): (&SourceFile, &'a Stored)) -> Option<(usize, &'a str)> {
    let text = file.text.get(source.at.start..source.at.end)?;
    let name = source.name.as_str();
    let mut matches = text.lines().enumerate().filter(|(_, line)| {
        line.split(|c: char| c != '_' && !c.is_alphanumeric()).any(|word| word == name)
    });
    let (offset, _) = matches.next()?;
    matches.next().is_none().then(|| (file.place(source.at.start).line + offset, name))
}

/// Something changes that somebody else has, and the first line of the function does not say so.
pub fn changed(
    body: &Body,
    owner: &Owner,
    slot: Slot,
    span: Span,
    ty: &Type,
    source: Option<(&SourceFile, &Stored)>,
) -> Diagnostic {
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
            format!("`{changed}` and `{name}` may share a value of type `{ty}`; changing it would also affect the caller's `{name}`")
        }
        _ => format!("`{name}` belongs to the caller, who would see the change"),
    };

    let span = if held { Span::new(given.site, given.site + name.len()) } else { span };
    let wrong = Diagnostic::new(Kind::Type, span, message)
        .in_python("this operation could change an argument; modify a local copy instead");
    if let Some((line, input)) = source.and_then(copy_site).filter(|_| changed.is_some()) {
        return wrong.or(format!("store a copy on line {line}"), format!("clone({input})"));
    }

    let wrong = said_first(wrong, body, given, name);
    if held
        || body.slots[slot].ty.has(&Type::atomic_state)
        || given.ty.has(&|one| matches!(one, Type::Iterator(_)) || one.atomic_state())
    {
        wrong
    } else {
        let (means, write) = own(changed.unwrap_or(name));
        wrong.or(means, write)
    }
}
