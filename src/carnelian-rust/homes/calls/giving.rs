//! What a call gives, keeps and changes.

use std::collections::BTreeMap;

use crate::check::moved_type;
use crate::contracts::{Gives, Iteration};
use crate::homes::choosing::operation;
use crate::homes::flow::Flow;
use crate::homes::owners::{Owned, Owner};
use crate::program::{ExprKind, RustCall};
use crate::steps::{Does, Kind, LentBy, Slot};
use crate::types::builtins::{Function, Method};
use crate::types::Type;

/// What a function does with what it gets.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Summary {
    /// The names of its parameters.
    pub names: Vec<String>,
    /// The types of its parameters.
    pub takes: Vec<Type>,
    /// What it gives may be one of its parameters, or have one in it.
    pub gives: Owned,
    /// For each parameter, those that are in it afterwards.
    pub keeps: BTreeMap<Slot, Owned>,
    /// For each parameter, the types of what changes in it.
    pub changes: BTreeMap<Slot, Vec<Type>>,
    /// For each parameter, the types of the things in it that lose what stands right in them.
    pub moves: BTreeMap<Slot, Vec<Type>>,
}

impl Summary {
    /// The same, as a file sees it from which `path` leads to this one.
    pub fn seen_by(&self, path: &str) -> Self {
        let types = |all: &Vec<Type>| all.iter().map(|ty| moved_type(path, ty)).collect();
        Self {
            names: self.names.clone(),
            takes: types(&self.takes),
            gives: self.gives.seen_by(path),
            keeps: self.keeps.iter().map(|(at, owned)| (*at, owned.seen_by(path))).collect(),
            changes: self.changes.iter().map(|(at, all)| (*at, types(all))).collect(),
            moves: self.moves.iter().map(|(at, all)| (*at, types(all))).collect(),
        }
    }

    /// Notes that these are in a parameter afterwards.
    pub fn keeps(&mut self, into: Slot, owned: &Owned) {
        if owned.is_nobodys() {
            return;
        }
        self.keeps.entry(into).or_default().takes_in(owned);
    }

    /// Everything that either of two says.
    pub fn joins(&mut self, other: &Summary) {
        self.names.clone_from(&other.names);
        self.takes.clone_from(&other.takes);
        self.gives.joins(&other.gives);
        for (into, owned) in &other.keeps {
            self.keeps.entry(*into).or_default().joins(owned);
        }

        for (all, more) in [(&mut self.changes, &other.changes), (&mut self.moves, &other.moves)] {
            for (param, types) in more {
                let all = all.entry(*param).or_default();
                for ty in types {
                    if !all.contains(ty) {
                        all.push(ty.clone());
                    }
                }
            }
        }
    }
}

impl Flow<'_> {
    /// The inputs a crate changes, and those its iterator borrows.
    fn of_crate(&mut self, into: Option<Slot>, call: &RustCall, args: &[Slot]) -> Owned {
        if let Some(slot) = into.filter(|slot| matches!(self.body.slots[*slot].kind, Kind::Walk)) {
            self.sources.insert(slot, call.looks_into.clone());
        }

        for (value, arg) in call.values().into_iter().zip(args) {
            if matches!(value.kind, ExprKind::Lend(_)) {
                self.changes(*arg);
            }
        }
        let mut owned = self.any_of(args);
        if call.looks_into.is_empty() && !call.lends_items() || self.is_guard(into, call) {
            owned.endpoints.clear();
        }
        owned
    }

    /// A call: first what it changes, then what it keeps, and then what it gives.
    pub fn call(&mut self, into: Option<Slot>, does: &Does, args: &[Slot]) {
        self.moves_by(does, args, into);
        let mut gives = match does.itself() {
            Does::Function { name, changes, .. } => self.of_program(name, changes, args),
            Does::Method { class, name, changes, .. }
            | Does::Static { class, name, changes, .. } => {
                self.of_program(&format!("{class}.{name}"), changes, args)
            }

            Does::Crate(call) => self.of_crate(into, call, args),

            Does::Next { .. } => self.steps_on(args),
            Does::Value => {
                self.forget_last(None);
                self.any_of(args)
            }

            Does::Part(method) => self.of_method(*method, args),
            Does::Builtin(Function::Clone | Function::CloneRound) => Owned::default(),
            Does::Builtin(Function::Min | Function::Max) => self.any_of(args).part(),

            Does::Order { .. }
            | Does::Delete
            | Does::DeleteSlice { .. }
            | Does::MovesAll
            | Does::PutSlice { .. } => {
                self.edits(does, args);
                Owned::default()
            }

            Does::HandsOver => self.gives_away(args[0]),
            Does::As => self.of(args[0]),
            // What is lent stays that of the caller, also under a name that knows its parts.
            Does::Holds if !self.body.slots[args[0]].is_own => self.of(args[0]),

            // An object has what it is made of.
            Does::New { .. } => self.any_of(args).held(),
            does => self.of_row(into, does, args),
        };

        if let Some(into) = into {
            gives.joins(&self.viewed(into));
            self.gets(into, gives);
            self.guard(into, does, args);
            if let Does::Part(Method::Get | Method::SetDefault) = does {
                self.parents.insert(into, args[0]);
            }
            if matches!(does, Does::Negate) {
                self.turns(into, args[0]);
            }
        }
    }

    /// Any other operation, by what its row says that it gives.
    fn of_row(&mut self, into: Option<Slot>, does: &Does, args: &[Slot]) -> Owned {
        let owned = self.any_of(args);
        let Some(row) = operation(self.body, does, args, into) else { return owned };
        let moves_on = matches!(
            does,
            Does::Iterate(
                Iteration::Close | Iteration::Default | Iteration::Next | Iteration::Optional
            )
        );
        if row.changes() || moves_on {
            self.changes(args[0]);
        }

        match row.gives {
            Gives::Nothing | Gives::Value | Gives::New | Gives::Shared => owned.fresh(),
            Gives::Pointer | Gives::Part(_) => owned.part(),
            Gives::PartOr(_) | Gives::OneOf | Gives::Piece(_) => {
                let mut all = owned.part();
                all.joins(&owned);
                all
            }
        }
    }

    /// The next item of a walk, whose sources stay as they are.
    fn steps_on(&mut self, args: &[Slot]) -> Owned {
        if matches!(self.body.slots[args[0]].ty, Type::Iterator(_)) {
            self.changes(args[0]);
        }
        if let Some(sources) = self.sources.get(&args[0]) {
            self.walking.extend(sources);
        }
        self.any_of(args).fresh()
    }

    /// What changes the places of things in a list or a dict.
    fn edits(&mut self, does: &Does, args: &[Slot]) {
        self.changes(args[0]);

        match does {
            Does::MovesAll => {
                self.moves(args[1]);
                let items = self.of(args[0]).fresh();
                self.takes_in(args[1], &items);
            }
            Does::PutSlice { .. } => {
                let items = self.of(args[1]).held();
                self.takes_in(args[0], &items);
            }
            _ => {}
        }
    }

    /// What a function gave as a `view`, which stays with whoever has it.
    fn viewed(&self, slot: Slot) -> Owned {
        let kept = &self.body.slots[slot];
        let Some(LentBy { name, is_list }) = &kept.lent_by else {
            return Owned::default();
        };
        let lent = Owned::by(&Owner::View(name.clone()), &kept.ty, self.reach);
        if *is_list {
            lent.fresh()
        } else {
            lent
        }
    }

    /// Whatever one of these may be.
    fn any_of(&self, args: &[Slot]) -> Owned {
        let mut owned = Owned::default();
        args.iter().for_each(|arg| owned.joins(&self.of(*arg)));
        owned
    }

    /// A call of a function of the program.
    fn of_program(&mut self, name: &str, changes: &[usize], args: &[Slot]) -> Owned {
        let Some(summary) = self.summaries.get(name).cloned() else {
            changes.iter().for_each(|at| self.changes(args[*at]));
            return Owned::default();
        };

        for at in changes {
            let arg = args[*at];
            let own = self.body.slots[arg].ty.bare().clone();
            let types = summary.changes.get(at).map_or(std::slice::from_ref(&own), Vec::as_slice);
            for ty in types {
                self.changes_of(arg, if summary.takes.get(*at) == Some(ty) { &own } else { ty });
            }
            let moved = summary.moves.get(at).into_iter().flatten();
            moved.for_each(|ty| self.moves_of(arg, ty));
        }

        // A parameter itself is the argument, and anything else of it is a part of that.
        let given = |owner: &Owner, ty: &Type| match owner {
            Owner::Param(at) => {
                let owned = args.get(*at).map(|arg| self.of(*arg)).unwrap_or_default();
                match summary.takes.get(*at) == Some(ty) {
                    true => owned,
                    false => owned.part(),
                }
            }
            Owner::File(_) | Owner::View(_) => Owned::by(owner, ty, self.reach),
        };

        let as_here = |owned: &Owned| {
            let mut here = Owned::default();
            for &arg in owned.endpoints.iter().filter_map(|&i| args.get(i)) {
                here.also(&self.of(arg));
            }
            owned.itself.iter().for_each(|(owner, ty)| here.joins(&given(owner, ty)));
            owned.inside.iter().for_each(|(owner, ty)| here.takes_in(&given(owner, ty)));
            here
        };

        let kept: Vec<(usize, Owned)> =
            summary.keeps.iter().map(|(into, owned)| (*into, as_here(owned))).collect();
        let gives = as_here(&summary.gives);
        for (into, owned) in kept {
            if let Some(arg) = args.get(into) {
                self.takes_in(*arg, &owned);
            }
        }
        gives
    }

    /// A method of the language.
    fn of_method(&mut self, method: Method, args: &[Slot]) -> Owned {
        let of = self.of(args[0]);
        let row = operation(self.body, &Does::Part(method), args, None);
        if row.as_ref().is_some_and(|row| row.changes()) {
            self.changes(args[0]);
            for arg in &args[1..] {
                let owned = self.of(*arg);
                self.takes_in(args[0], &owned);
            }
        }

        if method == Method::Append {
            let owned = self.of(args[1]);
            self.ends_with(args[0], owned);
        }

        // What stands in it, or something else that was given.
        if row.is_some_and(|row| row.gives == Gives::Pointer) {
            let mut part = of.part();
            args[1..].iter().for_each(|arg| part.joins(&self.of(*arg)));
            return part;
        }
        self.any_of(args).fresh()
    }
}
