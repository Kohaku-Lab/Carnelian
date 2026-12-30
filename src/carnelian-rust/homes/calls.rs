//! What a call gives, keeps and changes.

use std::collections::BTreeMap;

use crate::homes::flow::Flow;
use crate::homes::owners::{Owned, Owner};
use crate::program::ExprKind;
use crate::steps::{Does, Slot};
use crate::types::builtins::{Function, Method};
use crate::types::Type;

/// What a function does with what it gets.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Summary {
    /// The types of its parameters.
    pub takes: Vec<Type>,
    /// What it gives may be one of its parameters, or have one in it.
    pub gives: Owned,
    /// For each parameter, those that are in it afterwards.
    pub keeps: BTreeMap<Slot, Owned>,
    /// For each parameter, the types of what changes in it.
    pub changes: BTreeMap<Slot, Vec<Type>>,
}

impl Summary {
    /// Notes that these are in a parameter afterwards.
    pub fn keeps(&mut self, into: Slot, owned: &Owned) {
        self.keeps.entry(into).or_default().takes_in(owned);
    }

    /// Everything that either of two says.
    pub fn joins(&mut self, other: &Summary) {
        self.takes.clone_from(&other.takes);
        self.gives.joins(&other.gives);
        for (into, owned) in &other.keeps {
            self.keeps.entry(*into).or_default().joins(owned);
        }

        for (param, types) in &other.changes {
            let all = self.changes.entry(*param).or_default();
            for ty in types {
                if !all.contains(ty) {
                    all.push(ty.clone());
                }
            }
        }
    }
}

impl Flow<'_> {
    /// The inputs a crate changes, and those its iterator borrows.
    fn of_crate(
        &mut self,
        into: Option<Slot>,
        call: &crate::program::RustCall,
        args: &[Slot],
    ) -> Owned {
        if let Some(slot) =
            into.filter(|slot| matches!(self.body.slots[*slot].kind, crate::steps::Kind::Walk))
        {
            self.sources.insert(slot, call.looks_into.clone());
        }

        for (value, arg) in call.values().into_iter().zip(args) {
            if matches!(value.kind, ExprKind::Lend(_)) {
                self.changes(*arg);
            }
        }
        self.any_of(args)
    }

    /// A call: first what it changes, then what it keeps, and then what it gives.
    pub fn call(&mut self, into: Option<Slot>, does: &Does, args: &[Slot]) {
        let gives = match does.itself() {
            Does::Function { name, changes, .. } => self.of_program(name, changes, args),
            Does::Method { class, name, changes, .. }
            | Does::Static { class, name, changes, .. } => {
                self.of_program(&format!("{class}.{name}"), changes, args)
            }

            Does::Crate(call) => self.of_crate(into, call, args),

            Does::Next { .. } => {
                if let Some(sources) = self.sources.get(&args[0]) {
                    self.walking.extend(sources);
                }
                self.any_of(args).fresh()
            }
            Does::Value => {
                self.forget_last(None);
                self.any_of(args)
            }
            Does::Part(method) => self.of_method(*method, args),
            Does::Builtin(Function::Clone) => Owned::default(),
            Does::Builtin(Function::Min | Function::Max) => self.any_of(args).part(),

            Does::Order { .. } | Does::Delete | Does::DeleteSlice { .. } => {
                self.changes(args[0]);
                Owned::default()
            }
            Does::PutSlice { .. } => {
                self.changes(args[0]);
                let items = self.of(args[1]).held();
                self.takes_in(args[0], &items);
                Owned::default()
            }
            Does::HandsOver => self.gives_away(args[0]),
            Does::As => self.of(args[0]),

            // Everything else makes something new of what is in the things that it gets.
            _ => self.any_of(args).fresh(),
        };

        if let Some(into) = into {
            self.gets(into, gives);
            if let Does::Part(Method::Get | Method::SetDefault) = does {
                self.parents.insert(into, args[0]);
            }
            if matches!(does, Does::Negate) {
                self.turns(into, args[0]);
            }
        }
    }

    /// Whatever one of these may be.
    fn any_of(&self, args: &[Slot]) -> Owned {
        let mut owned = Owned::default();
        args.iter().for_each(|arg| owned.joins(&self.of(*arg)));
        owned
    }

    /// A call of a function of the program. One of another file says only what it changes.
    fn of_program(&mut self, name: &str, changes: &[usize], args: &[Slot]) -> Owned {
        let Some(summary) = self.summaries.get(name).cloned() else {
            changes.iter().for_each(|at| self.changes(args[*at]));
            return Owned::default();
        };

        for at in changes {
            let own = vec![self.body.slots[args[*at]].ty.bare().clone()];
            let types = summary.changes.get(at).unwrap_or(&own);
            types.iter().for_each(|ty| self.changes_of(args[*at], ty));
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
            Owner::File(_) => Owned::by(owner, ty, self.reach),
        };

        let as_here = |owned: &Owned| {
            let mut here = Owned::default();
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
        if method.changes() {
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

        match method {
            Method::Pop | Method::PopItem | Method::Get | Method::SetDefault => {
                let mut part = of.part();
                args[1..].iter().for_each(|arg| part.joins(&self.of(*arg)));
                part
            }
            _ => self.any_of(args).fresh(),
        }
    }
}
