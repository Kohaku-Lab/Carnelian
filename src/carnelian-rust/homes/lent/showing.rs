//! Objects that stand right in another one, and would be kept by what writes them as text.

use crate::contracts::Runs;
use crate::diagnostics::{Diagnostic, Kind};
use crate::homes::choosing::operation;
use crate::homes::lent::Lends;
use crate::homes::name_of;
use crate::program::{Class, Program};
use crate::steps::{Body, Does, Line, Slot, Step};
use crate::types::{short, Type};

/// A field that somebody owns, whose class keeps the object in its `__repr__`.
struct Keeping<'a> {
    of: &'a Class,
    field: &'a str,
    class: &'a Class,
}

/// Every line that writes an object with such a field.
pub fn kept(program: &Program, body: &Body, lends: &Lends) -> Vec<Diagnostic> {
    let mut found = Vec::new();
    lines(program, body, &body.lines, lends, &mut found);
    found
}

/// Goes through these lines and the blocks below them.
fn lines(program: &Program, body: &Body, all: &[Line], lends: &Lends, found: &mut Vec<Diagnostic>) {
    for line in all {
        if let Step::Call { does, args, into } | Step::Try { does, args, into, .. } = &line.step {
            let shown = args
                .iter()
                .enumerate()
                .filter(|(at, slot)| shows(program, body, does, (*at, **slot), args, *into));
            let mut types = shown.map(|(_, slot)| &body.slots[*slot].ty);
            let keeping = types.find_map(|ty| inside(program, ty, lends, &mut Vec::new()));
            found.extend(keeping.map(|one| one.refused(line)));
        }

        let below = line.step.below();
        below.into_iter().for_each(|below| lines(program, body, below, lends, found));
    }
}

/// Whether a step writes an argument as text, or a function with an open type does.
fn shows(
    program: &Program,
    body: &Body,
    does: &Does,
    (at, slot): (usize, Slot),
    args: &[Slot],
    into: Option<Slot>,
) -> bool {
    if does.name().is_some() {
        let is_open = match does.itself() {
            Does::Function { open, .. } | Does::Static { open, .. } => open.contains(&at),
            Does::Method { open, .. } => at.checked_sub(1).is_some_and(|at| open.contains(&at)),
            _ => false,
        };
        return is_open && program.shown_args.contains(&body.slots[slot].ty);
    }
    operation(body, does, args, into).is_some_and(|row| row.runs.contains(&Runs::Shows))
}

/// The first such field in what the text of a type is made of.
fn inside<'a>(
    program: &'a Program,
    ty: &Type,
    lends: &Lends,
    seen: &mut Vec<String>,
) -> Option<Keeping<'a>> {
    match ty {
        Type::Maybe(one) | Type::List(one) | Type::Set(one) | Type::Own(one) => {
            inside(program, one, lends, seen)
        }
        Type::Dict(key, one) => {
            [key, one].into_iter().find_map(|one| inside(program, one, lends, seen))
        }
        Type::Tuple(all) => all.iter().find_map(|one| inside(program, one, lends, seen)),

        Type::Class(name, _) if !seen.contains(&name.path) => {
            seen.push(name.path.clone());
            let of = class_of(program, &name.path).filter(|one| !one.says.repr)?;
            of.fields.iter().find_map(|field| match keeps(program, &field.ty, lends) {
                Some(class) => Some(Keeping { of, field: &field.name, class }),
                None => inside(program, &field.ty, lends, seen),
            })
        }
        _ => None,
    }
}

/// The class of something that stands right here, where its `__repr__` keeps it.
fn keeps<'a>(program: &'a Program, ty: &Type, lends: &Lends) -> Option<&'a Class> {
    let Type::Own(inner) = ty else { return None };
    match inner.as_ref() {
        Type::Class(name, _) => {
            let says = name_of("__repr__", Some(&name.path));
            let is_lent = lends.get(&says).is_some_and(|all| all.contains(&0));
            class_of(program, &name.path).filter(|one| one.says.repr && !is_lent)
        }
        Type::List(one) | Type::Maybe(one) | Type::Dict(_, one) => keeps(program, one, lends),
        _ => None,
    }
}

/// A class of this file or another one.
fn class_of<'a>(program: &'a Program, path: &str) -> Option<&'a Class> {
    program.classes.iter().chain(&program.others).find(|one| one.name.path == path)
}

impl Keeping<'_> {
    /// Says which text cannot be made, and what would let it.
    fn refused(&self, line: &Line) -> Diagnostic {
        let (of, class) = (short(&self.of.name), short(&self.class.name));
        let message = format!(
            "`{}` stands right in a `{of}`, and `__repr__` of `{class}` would keep it elsewhere, too",
            self.field
        );
        Diagnostic::new(Kind::Type, line.span, message)
            .or("let it have a pointer", format!("{}: {class}", self.field))
            .or("say it there", format!("def __repr__(self) -> str:  # in {of}"))
    }
}
