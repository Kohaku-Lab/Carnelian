//! Objects that stand right in another one, and would be kept by what writes them as text or compares them.

use crate::contracts::Runs;
use crate::diagnostics::{Diagnostic, Kind};
use crate::homes::choosing::operation;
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
                let args = args.iter().enumerate().filter(|(at, slot)| {
                    is_asked(body, program, (*at, **slot), &(does, args, *into), asks)
                });
                let mut types = args.map(|(_, slot)| &body.slots[*slot].ty);
                let keeping =
                    types.find_map(|ty| Walk::new(program, lends, asks).inside(ty, (None, ty)));
                found.extend(keeping.map(|one| one.refused(line)));
            }
        }

        let below = line.step.below();
        below.into_iter().for_each(|below| lines(program, body, below, lends, found));
    }
}

/// Whether two of this type, or what they are made of, are only compared by methods that keep one of them.
pub fn keeps_when_equal(program: &Program, ty: &Type) -> bool {
    Walk::new(program, &program.lends, Asks::Equal).inside(ty, (None, ty)).is_some()
}

/// Whether a step does this with an argument, or a function with an open type does.
fn is_asked(
    body: &Body,
    program: &Program,
    (at, slot): (usize, Slot),
    call: &Call,
    asks: Asks,
) -> bool {
    let (does, args, into) = *call;
    if does.name().is_some() {
        let is_open = match does.itself() {
            Does::Function { open, .. } | Does::Static { open, .. } => open.contains(&at),
            Does::Method { open, .. } => at.checked_sub(1).is_some_and(|at| open.contains(&at)),
            _ => false,
        };
        let ty = &body.slots[slot].ty;
        return is_open && (asks == Asks::Equal || program.shown_args.contains(ty));
    }

    let runs = if asks == Asks::Text { Runs::Shows } else { Runs::Equals };
    operation(body, does, args, into).is_some_and(|row| row.runs.contains(&runs))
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
        let why = match self.above {
            Some(above) => format!("takes a `{}`, which has a pointer", short(above)),
            None => "would keep it elsewhere, too".to_owned(),
        };
        let message = format!("a `{class}` stands right in {place}, and its `{method}` {why}");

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
