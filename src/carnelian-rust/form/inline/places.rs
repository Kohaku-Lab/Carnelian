//! What the place of a value says about its type.

use crate::form::inline::values::does::wrapped;
use crate::form::inline::values::finding::find;
use crate::form::rust::{Expr, StmtKind};
use crate::layout::{self, data_name};
use crate::program::Program;

/// What a function of the program says about what it takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Takes {
    /// Each parameter has one type.
    Known,
    /// A parameter may have any type.
    Any,
    /// Nothing here knows the function.
    Unknown,
}

/// What the function with this name in Rust says about what it takes.
pub fn takes(program: &Program, function: &str) -> Takes {
    let is_open = match function.strip_suffix("::new") {
        Some(owner) => {
            let owner = owner.strip_suffix("Ref").unwrap_or(owner);
            let mut classes = program.classes.iter();
            classes.find(|one| data_name(&one.name) == owner).map(|one| !one.generics.is_empty())
        }
        None => {
            let mut functions = program.functions.iter();
            let found = functions.find(|one| layout::name(&one.name) == function);
            found.map(|one| !one.generics.is_empty())
        }
    };

    match is_open {
        Some(false) => Takes::Known,
        Some(true) => Takes::Any,
        None => Takes::Unknown,
    }
}

/// Whether a line says the type of what stands in it with this name, right there or around it.
pub fn says_type(line: &StmtKind, name: &str, program: &Program) -> bool {
    let is_said = matches!(
        line,
        StmtKind::Let { ty: Some(_), .. } | StmtKind::Return(_) | StmtKind::Assign { .. }
    );
    line.values().into_iter().find_map(|value| says(value, name, is_said, program)) == Some(true)
}

/// The same for a value of which the type `is_said`, or nothing if the name is not in it.
fn says(value: &Expr, name: &str, is_said: bool, program: &Program) -> Option<bool> {
    let is_it = |one: &Expr| matches!(one, Expr::Name(one) if one == name);
    if is_it(value) {
        return Some(is_said);
    }

    if let Some(inside) = wrapped(value) {
        return says(inside, name, is_said, program);
    }
    let mut inside: Box<dyn Iterator<Item = (&Expr, bool)>> = match value {
        Expr::Items(all) | Expr::Array(all) | Expr::Tuple(all) => {
            Box::new(all.iter().map(|one| (one, is_said)))
        }
        Expr::Call { function, args } => {
            let is_said = takes(program, function) == Takes::Known;
            Box::new(args.iter().map(move |one| (one, is_said)))
        }

        // A reference to a list may become one to its items, which hides what the list has to be.
        Expr::Borrow(one) => Box::new(std::iter::once((&**one, is_said && !is_it(one)))),

        Expr::Written(parts) => Box::new(parts.iter().enumerate().filter_map(|(at, part)| {
            let before = at.checked_sub(1).and_then(|at| parts[at].as_ref().ok());
            let is_pushed = before.is_some_and(|text| text.ends_with(".push("));
            part.as_ref().err().map(|one| (one, is_pushed))
        })),
        _ => return find(value, name, &mut Vec::new()).then_some(false),
    };
    inside.find_map(|(one, is_said)| says(one, name, is_said, program))
}
