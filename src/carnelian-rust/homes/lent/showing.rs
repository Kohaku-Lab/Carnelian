//! Objects that stand right in another one, and would be kept by what writes them as text or compares them.

use std::collections::BTreeSet;

use crate::contracts::Runs;
use crate::diagnostics::{Diagnostic, Kind};
use crate::homes::choosing::operation;
use crate::homes::lent::views::taken;
use crate::homes::lent::Lends;
use crate::homes::name_of;
use crate::program::{Class, Param, Program, Says};
use crate::steps::{Body, Does, Line, Slot, Step};
use crate::types::{short, Type};

/// What the language does with an object by a method of its class.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Asks {
    Text,
    Equal,
}

impl Asks {
    /// The method, and how many objects it gets.
    fn method(self) -> (&'static str, usize) {
        match self {
            Self::Text => ("__repr__", 1),
            Self::Equal => ("__eq__", 2),
        }
    }

    /// The types that functions may ask for it, and what a step says that does it.
    fn of(self, program: &Program) -> (&BTreeSet<(String, Type)>, Runs) {
        match self {
            Self::Text => (&program.shown_args, Runs::Shows),
            Self::Equal => (&program.compared_args, Runs::Equals),
        }
    }

    /// Whether a class has that method.
    fn is_said(self, says: Says) -> bool {
        match self {
            Self::Text => says.repr,
            Self::Equal => says.equal,
        }
    }
}

/// An object right inside of something, whose class keeps it in such a method.
struct Keeping<'a> {
    /// The class or the enum that it is in, and the name of that part.
    within: Option<Part<'a>>,
    /// The type of that part, or of the whole.
    of: &'a Type,
    class: &'a Class,
    asks: Asks,
    /// The class above, where the method takes one of that.
    above: Option<&'a str>,
}

/// What a step does, with what, and where the result goes.
type Call<'a> = (&'a Does, &'a [Slot], Option<Slot>);

/// A part of a class or an enum.
type Part<'a> = (&'a str, &'a str);

/// The types of everything that such a method is asked for.
struct Walk<'a> {
    program: &'a Program,
    lends: &'a Lends,
    asks: Asks,
    seen: Vec<&'a str>,
}

/// Every line that writes such an object as text, or compares it.
pub fn kept(program: &Program, body: &Body, lends: &Lends) -> Vec<Diagnostic> {
    let mut found = Vec::new();
    lines(program, body, &body.lines, lends, &mut found);
    found
}

/// Goes through these lines and the blocks below them.
fn lines(program: &Program, body: &Body, all: &[Line], lends: &Lends, found: &mut Vec<Diagnostic>) {
    for line in all {
        if let Step::Call { does, args, into } | Step::Try { does, args, into, .. } = &line.step {
            for asks in [Asks::Text, Asks::Equal] {
                let types = asked(program, body, &(does, args, *into), asks);
                let keeping = types
                    .into_iter()
                    .find_map(|ty| Walk::new(program, lends, asks).inside(ty, (None, ty)));
                found.extend(keeping.map(|one| one.refused(line)));
            }
        }

        if let Step::Call { does: Does::Compare(_), args, .. } = &line.step {
            let kept = args.iter().filter(|slot| is_kept_if_there(program, body, lends, **slot));
            found.extend(kept.map(|slot| taken(body, *slot, line, None)));
        }

        let below = line.step.below();
        below.into_iter().for_each(|below| lines(program, body, below, lends, found));
    }
}

/// Whether an object that may be missing stands right in something, and its `__eq__` keeps it.
fn is_kept_if_there(program: &Program, body: &Body, lends: &Lends, slot: Slot) -> bool {
    let kept = &body.slots[slot];
    let Type::Maybe(ty) = &kept.ty else { return false };
    kept.is_part && Walk::new(program, lends, Asks::Equal).keeps(ty).is_some()
}

/// Whether two of this type, or what they are made of, are only compared by methods that keep one of them.
pub fn keeps_when_equal(program: &Program, ty: &Type) -> bool {
    Walk::new(program, &program.lends, Asks::Equal).inside(ty, (None, ty)).is_some()
}

/// The types that a step does this with, or that a function with such a bound may do it with.
fn asked<'a>(program: &'a Program, body: &'a Body, call: &Call<'a>, asks: Asks) -> Vec<&'a Type> {
    let (does, args, into) = *call;
    let ty = |slot: &Slot| &body.slots[*slot].ty;
    let made = match does.itself() {
        Does::New { class, .. } => Some(class.clone()),
        does => does.name(),
    };

    if let Some(name) = made {
        let name = short(&name).rsplit('.').next().unwrap_or_default();
        let (bounds, _) = asks.of(program);
        let types = args.iter().chain(&into).map(ty);
        let is_there = |one: &Type| types.clone().any(|ty| ty.has(&|part| part == one));
        let bounds = bounds.iter().filter(|(of, one)| of == name && is_there(one));
        return bounds.map(|(_, one)| one).collect();
    }

    let Some(row) = operation(body, does, args, into) else { return Vec::new() };
    let (_, runs) = asks.of(program);
    args.iter().filter(|_| row.runs.contains(&runs)).map(ty).collect()
}

impl<'a> Walk<'a> {
    /// One that has looked at nothing.
    fn new(program: &'a Program, lends: &'a Lends, asks: Asks) -> Self {
        Self { program, lends, asks, seen: Vec::new() }
    }

    /// The first such object in what a type is made of.
    fn inside(
        &mut self,
        ty: &'a Type,
        (within, of): (Option<Part<'a>>, &'a Type),
    ) -> Option<Keeping<'a>> {
        match ty {
            Type::Own(one) => match self.keeps(one) {
                Some((class, above)) => Some(Keeping { within, of, class, asks: self.asks, above }),
                None => self.inside(one, (within, of)),
            },

            Type::Maybe(one) | Type::List(one) | Type::Set(one) => self.inside(one, (within, of)),
            Type::Dict(key, one) => {
                self.inside(key, (within, of)).or_else(|| self.inside(one, (within, of)))
            }
            Type::Tuple(all) => all.iter().find_map(|one| self.inside(one, (within, of))),

            Type::Class(name, _) => {
                let one = class_of(self.program, &name.path)?;
                let is_new = self.is_new(&one.name.path, self.asks.is_said(one.says));
                is_new.then(|| self.fields(&one.name.path, &one.fields))?
            }

            Type::Enum(one) => {
                let mut all = self.program.enums.iter().chain(&self.program.other_enums);
                let one = all.find(|other| other.name == one.name)?;
                let is_new = self.is_new(&one.name, self.asks.is_said(one.says));
                let mut variants = one.variants.iter().filter(|_| is_new);
                variants.find_map(|variant| self.fields(&one.name, &variant.parts))
            }
            _ => None,
        }
    }

    /// Whether the parts of a type are asked instead of itself, which nobody has looked at so far.
    fn is_new(&mut self, of: &'a str, says: bool) -> bool {
        let is_new = !says && !self.seen.contains(&of);
        self.seen.push(of);
        is_new
    }

    /// The first one in these parts.
    fn fields(&mut self, of: &'a str, fields: &'a [Param]) -> Option<Keeping<'a>> {
        fields.iter().find_map(|one| {
            let part = (of, one.name.as_str());
            self.inside(&one.ty, (Some(part), &one.ty))
        })
    }

    /// The class of an object, where its own method keeps it. One that takes an object of a class above, which it then
    /// says, would not know what the other one is.
    fn keeps(&self, ty: &Type) -> Option<(&'a Class, Option<&'a str>)> {
        let Type::Class(name, _) = ty.bare() else { return None };
        let (method, count) = self.asks.method();
        let all = self.lends.get(&name_of(method, Some(&name.path)));
        let is_lent = all.is_some_and(|all| (0..count).all(|at| all.contains(&at)));
        let class = class_of(self.program, &name.path).filter(|one| self.asks.is_said(one.says))?;

        let own = class.methods.iter().find(|one| one.name == method && one.above_of.is_none());
        let above = own.and_then(|one| match &one.params.first()?.ty {
            Type::Class(of, _) if of.path != name.path => Some(of.path.as_str()),
            _ => None,
        });
        (!is_lent || above.is_some()).then_some((class, above))
    }
}

/// A class of this file or another one.
fn class_of<'a>(program: &'a Program, path: &str) -> Option<&'a Class> {
    program.classes.iter().chain(&program.others).find(|one| one.name.path == path)
}

impl Keeping<'_> {
    /// Says what cannot be asked, and what would let it.
    fn refused(&self, line: &Line) -> Diagnostic {
        let (class, (method, _)) = (short(&self.class.name), self.asks.method());
        let place = match self.within {
            Some((of, _)) => format!("a `{}`", short(of)),
            None => "a list or a dict".to_owned(),
        };

        let message = match self.above {
            Some(above) => format!(
                "Carnelian cannot yet compare a `{class}` that stands right in {place} by the `{method}` of `{}`",
                short(above)
            ),
            None => format!(
                "a `{class}` stands right in {place}, and its `{method}` would keep it elsewhere, too"
            ),
        };

        // The same type with a pointer in that place.
        let ty = self.of.to_string().replace("own ", "");
        let wrong = Diagnostic::new(Kind::Type, line.span, message);
        match self.within {
            Some((of, name)) => wrong
                .or("let it have a pointer", format!("{name}: {ty}"))
                .or("say it there", format!("def {method}(...):  # in {}", short(of))),
            None => wrong.or("let it have pointers", ty),
        }
    }
}
