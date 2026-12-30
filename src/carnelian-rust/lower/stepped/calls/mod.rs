//! What a call does, written as the value of the program that it stands for.

mod crates;
mod edits;
mod items;
mod kinds;

use crate::lower::forms::{Expr, Helper, Stmt, StmtKind};
use crate::lower::names::{copy_name, method_name};
use crate::lower::stepped::calls::crates::is_file;
use crate::lower::stepped::calls::kinds::{gives_an_item, is_fallible};
use crate::lower::stepped::{flow, is_place, is_pointed, is_shared, shared, shared_as, Stepped};
use crate::lower::types::any_name;
use crate::lower::values::calls::in_brackets;
use crate::program::{self, FileCall};
use crate::steps::{Does, Line, Slot, Step};
use crate::types::builtins::Function;
use crate::types::{Size, Type};

/// What makes the value that is kept from what a call gives.
pub type Keeps = Box<dyn FnOnce(Expr) -> Expr>;

impl Stepped<'_, '_> {
    /// A call that cannot fail.
    pub fn call(&mut self, into: Option<Slot>, does: &Does, args: &[Slot]) -> Vec<StmtKind> {
        match (does, into) {
            // A file is gone through by asking it for the next line each time.
            (Does::Crate(one), Some(into)) if is_file(one, FileCall::Lines) => {
                self.files.insert(into, args[0]);
                return Vec::new();
            }

            (Does::Crate(one), _) if is_file(one, FileCall::Drop) => {
                let value = Expr::Name(self.name(args[0]));
                return vec![StmtKind::Value(Expr::call("std::mem::drop", value))];
            }

            (Does::Looks(changes), Some(into)) => {
                let method = if *changes { "borrow_mut" } else { "borrow" };
                let value = Some(Expr::Name(self.name(args[0])).method(method, Vec::new()));
                let name = self.name(into);
                return vec![StmtKind::Let { mutable: *changes, name, ty: None, value }];
            }

            (Does::Range { .. } | Does::Walk, Some(into)) => {
                let value = Some(match does {
                    Does::Range { is_back } => self.range(args, *is_back),
                    _ => self.walk(args[0]),
                });
                let name = self.name(into);
                return vec![StmtKind::Let { mutable: true, name, ty: None, value }];
            }

            (Does::HasCount(count), None) => {
                let list = format!("{}.borrow()", self.name(args[0]));
                let parts = vec!["_".to_owned(); *count];
                let location = self.low.stop_at(self.span);
                let kind = StmtKind::LetList { parts, list, mutable: false, location };
                let body = vec![Stmt { kind, span: self.span }];
                return vec![StmtKind::Value(Expr::Block { body, value: Box::new(Expr::Unit) })];
            }

            _ => {}
        }

        if let Some(lines) = self.edits(does, args) {
            return lines;
        }
        match self.result(into, does, args) {
            Some((made, keeps)) => self.takes(into, keeps(made)),
            None => vec![StmtKind::Value(self.no_rust(&format!("{does:?}")))],
        }
    }

    /// A range counted by ones in either direction, or by an explicit step.
    fn range(&mut self, args: &[Slot], is_back: bool) -> Expr {
        let [from, to] = [args[0], args[1]].map(|slot| Expr::Name(self.name(slot)));
        if let Some(step) = args.get(2) {
            if is_back {
                return self.no_rust("reversing a range with an explicit step");
            }
            let ends = vec![from, to, Expr::Name(self.name(*step)), self.low.line(self.span)];
            return self.low.help(Helper::Range, ends);
        }

        let range = Expr::Range { from: Box::new(from), to: Some(Box::new(to)) };
        if is_back {
            range.method("rev", vec![])
        } else {
            range
        }
    }

    /// The line that keeps what a call gives.
    pub fn takes(&mut self, into: Option<Slot>, value: Expr) -> Vec<StmtKind> {
        vec![match into {
            Some(slot) if matches!(self.body.slots[slot].kind, crate::steps::Kind::Walk) => {
                let mutable = !super::is_pointer(&self.body.slots[slot]);
                StmtKind::Let { mutable, name: self.name(slot), ty: None, value: Some(value) }
            }
            Some(into) => self.first(into, value, false),
            None => StmtKind::Value(value),
        }]
    }

    /// What is done with an error.
    fn of_error(&self, does: &Does, args: &[Slot]) -> Expr {
        let error = Expr::Name(self.name(args[0]));
        match does {
            Does::Says => error.method("to_string", vec![]),
            _ => error.method("because", vec![Expr::Name(self.name(args[1]))]),
        }
    }

    /// The Rust of a call, and what makes the value that is kept. `None` stands for one without any yet.
    pub fn result(
        &mut self,
        into: Option<Slot>,
        does: &Does,
        args: &[Slot],
    ) -> Option<(Expr, Keeps)> {
        let ty = into.map_or(Type::None, |into| self.body.slots[into].ty.clone());
        let as_it_is: Keeps = Box::new(|value| value);

        if let Some(made) = self.handed(does, args, &ty) {
            return Some(made);
        }
        match does {
            Does::Next { fails } => return Some((self.next(args[0], *fails), as_it_is)),
            Does::Entry(seen) => return Some((self.entry(args[0], args[1], *seen), as_it_is)),
            Does::Items => return Some((self.items(args[0])?, Box::new(shared))),
            Does::HashOwn => {
                let number = self.low.help(Helper::HashOwn, vec![Expr::Name(self.name(args[0]))]);
                return Some((number, as_it_is));
            }

            Does::Builtin(Function::Bytes) => {
                let source = &self.body.slots[args[0]].ty;
                if matches!(source, Type::List(item) if **item == Type::Sized(Size::U8)) {
                    return Some((self.copied(args[0]), as_it_is));
                }
            }

            Does::Builtin(Function::Clone) => return Some(self.cloned(args[0])),
            Does::Because | Does::Says => return Some((self.of_error(does, args), as_it_is)),

            Does::Value
            | Does::Await(_)
            | Does::Function { .. }
            | Does::Method { .. }
            | Does::Static { .. } => return self.of_program(into, does, args),
            Does::Crate(call) => return self.of_crate(call, args, &ty),
            _ => {}
        }

        self.operation(does, args, ty, into.is_some())
    }

    /// A copy with nothing in it that is anywhere else.
    fn cloned(&mut self, slot: Slot) -> (Expr, Keeps) {
        // What is only lent is no object of its own, and its copy is one.
        if self.is_view(slot) {
            let copied = self.copied(slot).borrow();
            let copy = Expr::call("carnelian_std::Apart::apart", copied);
            return (copy, Box::new(shared));
        }
        (self.copy_value(slot), Box::new(|value| value))
    }

    /// A trait object asks the concrete value for a new box.
    fn copy_value(&self, slot: Slot) -> Expr {
        let value = Expr::Name(self.name(slot));

        match &self.body.slots[slot].ty {
            Type::Any(owner, class) => {
                let method = copy_name(&any_name(owner, *class));
                value.method(&format!("{method}_apart"), vec![])
            }
            Type::Str => value.method("to_owned", vec![]),
            Type::Bytes => value.method("to_vec", vec![]),
            _ => Expr::call("carnelian_std::Apart::apart", self.looked_at(slot)),
        }
    }

    /// A call of a function that the program says or has as a value.
    fn of_program(
        &mut self,
        into: Option<Slot>,
        does: &Does,
        args: &[Slot],
    ) -> Option<(Expr, Keeps)> {
        let as_it_is: Keeps = Box::new(|value| value);

        match does {
            Does::Value => {
                let function = self.name(args[0]);
                let args = args[1..].iter().map(|arg| self.passed(*arg)).collect();
                Some((Expr::Call { function, args }, as_it_is))
            }

            Does::Await(one) => {
                let (made, keeps) = self.result(into, one, args)?;
                Some((made.awaited(), keeps))
            }
            Does::Function { name: function, types, open, changes, views, .. } => {
                let args = self.arguments(args, open, (views, changes));
                let function = self.low.function_name(function, &in_brackets(types));
                Some((Expr::Call { function, args }, as_it_is))
            }

            Does::Method { name: method, types, open, changes, views, .. } => {
                let of = Expr::Name(self.name(args[0]));
                let from_one =
                    |all: &[usize]| all.iter().filter_map(|at| at.checked_sub(1)).collect();
                let (views, changes): (Vec<_>, Vec<_>) = (from_one(views), from_one(changes));
                let args = self.arguments(&args[1..], open, (&views, &changes));
                let method = method_name(method) + &in_brackets(types);
                Some((of.method(&method, args), as_it_is))
            }

            Does::Static { class, class_types, name: method, types, open, changes, views } => {
                let args = self.arguments(args, open, (views, changes));
                let class = self.low.owner_name(class) + &in_brackets(class_types);
                let function = format!("{class}::{}{}", method_name(method), in_brackets(types));
                Some((Expr::Call { function, args }, as_it_is))
            }
            _ => None,
        }
    }

    /// A language operation and the representation of its result.
    fn operation(
        &mut self,
        does: &Does,
        args: &[Slot],
        ty: Type,

        keeps: bool,
    ) -> Option<(Expr, Keeps)> {
        let kind = self.kind(does, args, &ty)?;
        let value = program::Expr { kind, ty: ty.clone(), span: self.span };
        self.low.plan.changing.extend(value.changed().and_then(program::Expr::root));
        self.low.plan.asks = self.question(does, args);
        let fails = matches!(does, Does::Builtin(_)) && keeps && is_fallible(does, args, self);
        let made = if fails { self.low.plain(&value) } else { self.low.owned(&value) };
        self.low.plan.changing.clear();

        let as_it_is: Keeps = Box::new(|value| value);
        let is_new = is_shared(&ty) && !gives_an_item(does);
        Some((made, if is_new { shared_as(&ty) } else { as_it_is }))
    }

    /// Arguments for a function that borrows even the small values of its open types.
    fn arguments(&mut self, args: &[Slot], open: &[usize], how: (&[usize], &[usize])) -> Vec<Expr> {
        let (views, changes) = how;

        // An open type is the pointer to an object, which is what has the traits.
        let is_object = |slot: Slot| {
            let ty = &self.body.slots[slot].ty;
            is_pointed(ty) && matches!(ty, Type::Class(..))
        };
        let lent = args.iter().enumerate().any(|(at, &slot)| {
            let is_place = is_place(&self.body.slots[self.slots.of(slot)]);
            let is_lent = self.is_view(slot) || is_place;
            views.contains(&at) && open.contains(&at) && is_object(slot) && is_lent
        });
        if lent {
            return vec![self.no_rust("an object that is lent, for a type that is open")];
        }

        let arg = |(at, &slot): (usize, &Slot)| match views.contains(&at) {
            true if open.contains(&at) && is_object(slot) => match changes.contains(&at) {
                true => self.low.lend_receiver(&self.local(slot)),
                false => self.looked_at(slot),
            },
            true if self.is_view(slot) => Expr::Name(self.name(slot)),
            true if changes.contains(&at) && is_pointed(&self.body.slots[slot].ty) => {
                Expr::BorrowMut(Box::new(self.changed(slot).deref()))
            }
            true if changes.contains(&at) => self.low.lend_receiver(&self.local(slot)),

            true if !is_pointed(&self.body.slots[slot].ty) => self.looked_at(slot),
            true => Expr::Name(self.name(slot)).method("borrow", vec![]).deref().borrow(),
            false if open.contains(&at) => self.looked_at(slot),
            false => self.passed(slot),
        };
        args.iter().enumerate().map(arg).collect()
    }

    /// An argument for a function of the program.
    fn passed(&self, slot: Slot) -> Expr {
        match &self.body.slots[slot].ty {
            _ if self.is_own(slot) => Expr::Name(self.name(slot)),
            Type::Any(..) if self.body.slots[self.slots.of(slot)].given.is_none() => {
                Expr::Name(self.name(slot)).method("as_ref", vec![])
            }
            ty if ty.is_plain() => Expr::Name(self.name(slot)),
            _ => self.looked_at(slot),
        }
    }
}

/// The functions of the program that these lines call.
pub fn functions(lines: &[Line]) -> Vec<&str> {
    let mut all = Vec::new();

    for line in lines {
        if let Step::Call { does, .. } | Step::Try { does, .. } = &line.step {
            if let Does::Function { name, .. } = does.itself() {
                all.push(name.as_str());
            }
        }
        all.extend(flow::below(&line.step).into_iter().flat_map(|(lines, _)| functions(lines)));
    }
    all
}
