//! Puts a value where its name stands, with its type where nothing else says that.

use crate::form::inline::places::{takes, Takes};
use crate::form::inline::values::does::wrapped;
use crate::form::rust::{Expr, StmtKind};
use crate::program::Program;

/// Puts a value where its name stands in another one.
pub fn put_in(of: &mut Expr, name: &str, value: Expr) {
    replace(of, name, &mut Some(value), At::Known, None);
}

/// The same in a line.
pub fn put(line: &mut StmtKind, name: &str, value: Expr, program: &Program) {
    let mut value = Some(value);
    for one in line.values_mut() {
        replace(one, name, &mut value, At::Known, Some(program));
    }
}

/// Where a value stands, as far as a number has to say its type there.
#[derive(Clone, Copy, PartialEq, Eq)]
enum At {
    Known,
    /// Behind a reference, where any type would do.
    Open,
    /// In front of the name of a method.
    Receiver,
    /// In what a function takes that may be of any type.
    Any,
}

/// The same in one value.
fn replace(of: &mut Expr, name: &str, value: &mut Option<Expr>, at: At, program: Option<&Program>) {
    if matches!(of, Expr::Name(one) if one == name) {
        if let Some(value) = value.take() {
            *of = typed(value, at);
        }
        return;
    }
    if value.is_none() {
        return;
    }

    let is_kept = at == At::Any && wrapped(of).is_some();
    match of {
        Expr::Written(parts) => {
            for one in 0..parts.len() {
                let behind = parts.get(one + 1).and_then(|part| part.as_ref().ok());
                let is_receiver = behind.is_some_and(|text| text.starts_with('.'));

                if let Err(part) = &mut parts[one] {
                    let at = match is_receiver {
                        true => At::Receiver,
                        false if is_kept => At::Any,
                        false => At::Open,
                    };
                    replace(part, name, value, at, program);
                }
            }
        }

        Expr::Method { on, args, .. } => {
            replace(on, name, value, At::Receiver, program);
            args.iter_mut().for_each(|part| replace(part, name, value, At::Known, program));
        }

        _ => {
            let at = inside(of, at, program);
            let parts = of.all_parts_mut().into_iter();
            parts.for_each(|part| replace(part, name, value, at, program));
        }
    }
}

/// Where the parts of a value stand, when it stands there itself.
fn inside(of: &Expr, at: At, program: Option<&Program>) -> At {
    let is_any =
        |function: &str| program.is_some_and(|program| takes(program, function) == Takes::Any);

    match of {
        Expr::Call { function, .. } if is_any(function) => At::Any,
        _ if at == At::Any && wrapped(of).is_some() => At::Any,
        Expr::Items(_) | Expr::Tuple(_) | Expr::Borrow(_) if at == At::Any => At::Any,

        Expr::Borrow(_) | Expr::Format { .. } | Expr::Cast { .. } | Expr::As { .. } => At::Open,
        Expr::Call { .. } => At::Open,
        Expr::Help { helper, .. } if helper.takes_any() => At::Open,
        _ => At::Known,
    }
}

/// A number with its type, where nothing around it says that.
fn typed(value: Expr, at: At) -> Expr {
    let text = match value {
        Expr::Int(number) if at != At::Known || i32::try_from(number).is_err() => {
            format!("{number}_i64")
        }
        Expr::Float(number) if at != At::Known && number.is_finite() => format!("{number:?}_f64"),

        // The first item says it for the others.
        Expr::Items(mut all) if at == At::Any && !all.is_empty() => {
            let first = typed(all.remove(0), at);
            all.insert(0, first);
            return Expr::Items(all);
        }

        Expr::Tuple(all) if at == At::Any => {
            return Expr::Tuple(all.into_iter().map(|one| typed(one, at)).collect());
        }
        mut value if at == At::Any && wrapped(&value).is_some() => {
            for one in value.all_parts_mut() {
                *one = typed(std::mem::replace(one, Expr::Unit), at);
            }
            return value;
        }
        value => return value,
    };

    let is_split = at == At::Receiver && text.starts_with('-');
    Expr::Name(if is_split { format!("({text})") } else { text })
}
