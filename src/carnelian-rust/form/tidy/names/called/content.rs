//! What a value is, by how it is made.

use crate::form::inline::wrapped;
use crate::form::rust::{printed, Expr, Sign, Stmt, StmtKind};
use crate::form::tidy::names::called::known::{gives, Gives};
use crate::form::tidy::names::called::nouns::{says_much, several, single, small, word};
use crate::layout::method_name;
use crate::program::Program;

/// What helps to understand a value.
#[derive(Clone, Copy)]
pub struct Near<'a> {
    /// The lines before it in its block.
    pub before: &'a [Stmt],
    pub program: &'a Program,
}

/// What a value is, if something in it says that.
pub fn content(value: &Expr, near: Near) -> Option<String> {
    if let Some(inside) = wrapped(value) {
        return content(inside, near);
    }

    match value {
        Expr::Name(name) => named(name, near),
        Expr::Borrow(of)
        | Expr::BorrowMut(of)
        | Expr::Deref(of)
        | Expr::Try(of)
        | Expr::Await(of) => content(of, near),
        Expr::Cast { value, .. }
        | Expr::As { value, .. }
        | Expr::Payload { value, .. }
        | Expr::OrLeave { value, .. } => content(value, near),

        Expr::Field { name, .. } => word(name),
        Expr::Record { name, .. } => called(name),
        Expr::Format { .. } | Expr::Text(_) => Some("text".to_owned()),
        Expr::Closure { .. } | Expr::Function { .. } | Expr::Stored { .. } => {
            Some("function".to_owned())
        }
        Expr::Bool(_) | Expr::Not(_) | Expr::Matches { .. } => Some("holds".to_owned()),
        Expr::Binary { sign: Sign::Comparison(_) | Sign::Logic(_), .. } => Some("holds".to_owned()),

        Expr::Method { on, name, args } => method(on, name, args, near),
        Expr::Call { function, args } if function == "std::rc::Rc::new" => {
            args.first().and_then(|one| content(one, near))
        }
        Expr::Call { function, args } if function.ends_with("::apart") => {
            args.first().and_then(|one| content(one, near))
        }
        Expr::Call { function, .. } => called(function),
        Expr::Help { helper, args } | Expr::HelpAs { helper, args, .. } => {
            helped(helper.name(), args.first(), near)
        }
        Expr::Written(parts) => written(parts, near),

        Expr::Block { body, value, .. } => {
            content(value, Near { before: body, ..near }).or_else(|| content(value, near))
        }
        Expr::Choose { yes, no, .. } => {
            content(yes, near).filter(|yes| content(no, near).as_ref() == Some(yes))
        }
        _ => None,
    }
}

/// The part before the last of a value that comes out of another one: `first` in `first.at.x` for `first_at`.
pub fn owner(value: &Expr, near: Near) -> Option<String> {
    match value {
        // A letter needs to know the whole that it is a part of.
        Expr::Field { of, name } if name.len() == 1 => root(of).and_then(|one| named(one, near)),
        Expr::Field { of, .. } => content(of, near),
        Expr::Borrow(of) | Expr::BorrowMut(of) | Expr::Deref(of) | Expr::Try(of) => owner(of, near),
        Expr::Method { on, name, .. } => match gives(name) {
            Some(Gives::Same) => owner(on, near),
            Some(_) => None,
            None => content(on, near),
        },
        _ => wrapped(value).and_then(|one| owner(one, near)),
    }
}

/// The variable that a place begins with.
fn root(value: &Expr) -> Option<&str> {
    match value {
        Expr::Name(name) => Some(name),
        Expr::Field { of, .. } | Expr::Method { on: of, .. } => root(of),
        Expr::Borrow(of) | Expr::BorrowMut(of) | Expr::Deref(of) => root(of),
        _ => None,
    }
}

/// The letter of a field with the name of what has it: `first_x` for `first.at.x`.
pub fn lettered(value: &Expr, near: Near) -> Option<String> {
    match value {
        Expr::Field { name, .. } if name.len() == 1 => {
            owner(value, near).map(|owner| format!("{owner}_{name}"))
        }
        Expr::Borrow(of) | Expr::Deref(of) => lettered(of, near),
        _ => None,
    }
}

/// What a variable is. The `result` of a call is what that gives.
fn named(name: &str, near: Near) -> Option<String> {
    if name.trim_end_matches('_') == "result" {
        let is_it =
            |line: &Stmt| matches!(&line.kind, StmtKind::Let { name: one, .. } if one == name);
        let at = near.before.iter().rposition(is_it)?;
        return match &near.before[at].kind {
            StmtKind::Let { value: Some(value), .. } => {
                content(value, Near { before: &near.before[..at], ..near })
            }
            _ => None,
        };
    }

    let is_const = !name.contains("::") && name.chars().all(|one| !one.is_lowercase());
    let name = if is_const { name.to_lowercase() } else { name.to_owned() };
    let name = name.trim_matches('_').trim_start_matches("other_").to_owned();
    Some(name).filter(|name| says_much(name) && !name.ends_with(|one: char| one.is_numeric()))
}

/// What a function gives, by its name. One that makes a new thing gives that.
fn called(function: &str) -> Option<String> {
    if ["std::", "carnelian_std::", "crn::"].iter().any(|path| function.starts_with(path)) {
        let made = function.strip_suffix("::new").and_then(|ty| ty.rsplit("::").next());
        return made.filter(|ty| !ty.contains('>')).map(small).filter(|name| says_much(name));
    }

    let mut path = function.rsplit("::").filter(|part| !part.contains(['<', '>']));
    let last = path.next()?;
    let is_type = |part: &&str| part.starts_with(|one: char| one.is_uppercase());

    let name = match last {
        _ if is_type(&last) => small(last),
        "new" | "from" | "default" | "open" | "create" => {
            let ty = path.next().filter(is_type)?;
            small(ty.strip_suffix("Ref").unwrap_or(ty))
        }
        _ => last.trim_start_matches("get_").trim_matches('_').to_owned(),
    };
    Some(name).filter(|name| says_much(name))
}

/// What a method gives. That of another crate says nothing by its name.
fn method(on: &Expr, name: &str, args: &[Expr], near: Near) -> Option<String> {
    if matches!(name, "map" | "and_then" | "filter_map") {
        return mapped(on, args, near);
    }
    // Behind the name may be the type that it gives.
    let name = name.split("::").next().unwrap_or(name);
    if gives(name).is_some() {
        return helped(name, Some(on), near);
    }

    let name = printed(name);
    let mut own = near.program.classes.iter().flat_map(|one| &one.methods);
    let is_own = own.any(|one| method_name(&one.name) == name);
    called(name).filter(|_| is_own)
}

/// What comes out of a function for each of several, or for the one that may be there.
fn mapped(on: &Expr, args: &[Expr], near: Near) -> Option<String> {
    let [Expr::Closure { params, value }] = args else { return content(on, near) };
    let from = content(value, Near { before: &[], ..near });
    let is_same = from.is_none() || from.as_ref().is_some_and(|one| params.contains(one));

    match from {
        Some(one) if !is_same && walks(on) => Some(several(&one)),
        Some(one) if !is_same => Some(one),
        _ => content(on, near),
    }
}

/// Whether a value gives one after the other.
fn walks(value: &Expr) -> bool {
    match value {
        Expr::Method { on, name, .. } => {
            matches!(name.as_str(), "iter" | "into_iter" | "keys" | "values" | "chars") || walks(on)
        }
        _ => false,
    }
}

/// What a helper or a method of Rust gives for its first value.
fn helped(name: &str, first: Option<&Expr>, near: Near) -> Option<String> {
    let of = first.and_then(|one| content(one, near));
    match gives(name)? {
        Gives::Same => of,
        Gives::OneOf => of.and_then(|all| single(&all)),
        Gives::New(what) => Some(what.to_owned()),
        Gives::Count => {
            let one = of.map(|of| single(&of).unwrap_or(of));
            Some(one.map_or("count".to_owned(), |one| format!("{one}_count")))
        }
    }
}

/// What a value is that is partly written out.
fn written(parts: &[Result<String, Expr>], near: Near) -> Option<String> {
    let first = parts.iter().find_map(|part| part.as_ref().err());
    let head = parts.first().and_then(|part| part.as_ref().ok());
    let end = parts.last().and_then(|part| part.as_ref().ok());
    if end.is_some_and(|end| end.ends_with(".len() as i64)")) {
        return helped("len", first, near);
    }

    let call = head.and_then(|head| head.strip_prefix("crn::")).or_else(|| match parts {
        [Err(_), Ok(call), ..] => call.strip_prefix('.'),
        _ => None,
    });
    helped(call?.split('(').next()?, first, near)
}
