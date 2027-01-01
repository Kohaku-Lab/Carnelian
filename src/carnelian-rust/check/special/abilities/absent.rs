//! Open types of which a function or a class asks whether there is one.
//!
//! With `T | None` for its own use, `None` as a `T` would be one that is there. So no `T` may be None that stands in such a
//! type, here or in whatever this one is given to.

use std::collections::BTreeSet;

use crate::check::checker::{Checker, Head};
use crate::source::Span;
use crate::types::{short, Type, TypeParam};

/// A function or a class, or a method by its class and its name.
type Key = (Option<String>, String);

impl Checker {
    /// Notes the open types that may be None in this one, or that a class in it asks for.
    pub fn notes_absent(&mut self, ty: &Type) {
        if !self.open.is_empty() {
            let at = self.at.clone();
            self.absent_in(&at, ty);
        }
    }

    /// Goes on with the function around one in it, which asks for the same.
    pub fn absent_around(&mut self, around: Key) {
        let inner = std::mem::replace(&mut self.at, around);
        if let Some(names) = self.asks_none.remove(&inner) {
            self.asks_none.entry(self.at.clone()).or_default().extend(names);
        }
    }

    /// The same for the fields of a class.
    pub fn absent_fields(&mut self, class: &str, head: &Head) {
        let key = (None, class.to_owned());
        head.params.iter().for_each(|field| self.absent_in(&key, &field.ty));
    }

    /// Notes those of a type for whoever has it.
    fn absent_in(&mut self, at: &Key, ty: &Type) {
        let mut names = BTreeSet::new();
        for part in parts(ty) {
            match &part {
                Type::Maybe(inner) => names_of(inner, &mut names),
                Type::Class(class, args) => {
                    let asked = self.asked_of(&class.path, args);
                    asked.into_iter().for_each(|(_, arg)| names_of(arg, &mut names));
                }
                _ => {}
            }
        }

        if !names.is_empty() {
            self.asks_none.entry(at.clone()).or_default().extend(names);
        }
    }

    /// The types that a class is made for and asks for None, each with the name that it has there.
    fn asked_of<'a>(&self, class: &str, args: &'a [Type]) -> Vec<(String, &'a Type)> {
        let asked = self.absent_of(&(None, class.to_owned()));
        let open = self.open_classes.get(class).into_iter().flatten();
        let all = open.zip(args).filter(|(one, _)| asked.contains(&one.name));
        all.map(|(one, arg)| (one.name.clone(), arg)).collect()
    }

    /// The open types that a function asks for None. For a class that is what its fields and all its methods do.
    fn absent_of(&self, key: &Key) -> BTreeSet<String> {
        let (of, name) = key;
        let class = of.as_ref().unwrap_or(name);
        let is_in = |(one, other): &Key| match one {
            Some(one) => one == class && (of.is_none() || other == name),
            None => of.is_none() && other == name,
        };
        let all = self.asks_none.iter().filter(|(one, _)| is_in(one));
        all.flat_map(|(_, names)| names.iter().cloned()).collect()
    }

    /// Checks what an open type of a function stands for in one call.
    pub fn is_never_absent(
        &mut self,
        key: &Key,
        head: &Head,
        one: &TypeParam,
        ty: &Type,
        at: Span,
    ) {
        if !self.absent_of(key).contains(&one.name) {
            return;
        }

        let mut names = BTreeSet::new();
        names_of(ty, &mut names);
        if !names.is_empty() {
            self.asks_none.entry(self.at.clone()).or_default().extend(names);
        }

        if matches!(ty, Type::Maybe(_)) {
            let own = |ty: &Type| matches!(ty, Type::Param(other) if other.name == one.name);
            let given = head.params.iter().map(|param| param.ty.bare());
            let mut given = given.filter(|ty| ty.has(&own));

            let write = match given.next() {
                Some(Type::Dict(_, item)) if own(item) => {
                    "{key: one for key, one in d.items() if one is not None}"
                }
                Some(Type::List(item)) if own(item) => "[one for one in xs if one is not None]",
                _ => "if x is not None:",
            };
            self.says_absent(&key.1, &one.name, ty, (at, write));
        }
    }

    /// Checks each class in a type that a program writes or that a name has.
    pub fn has_no_absent(&mut self, ty: &Type, at: Span) {
        if self.asks_none.is_empty() {
            return;
        }

        let mut found = Vec::new();
        for part in parts(ty) {
            if let Type::Class(class, args) = &part {
                let asked = self.asked_of(&class.path, args).into_iter();
                let wrong = asked.filter(|(_, arg)| matches!(arg, Type::Maybe(_)));
                found.extend(wrong.map(|(name, arg)| (class.path.clone(), name, arg.clone())));
            }
        }

        for (class, name, arg) in found {
            let write = format!("{}[{}]", short(&class), arg.bare());
            self.says_absent(&class, &name, &arg, (at, &write));
        }
    }

    /// Says that a type may not be None, as the function or class could not tell that from nothing.
    fn says_absent(&mut self, of: &str, name: &str, ty: &Type, (at, write): (Span, &str)) {
        let of = short(of);
        let message = format!(
            "`{name}` of `{of}` cannot be {ty}: None already says in `{of}` that there is no `{name}`, and nobody could tell the two apart"
        );
        if !self.found.iter().any(|one| one.span == at && one.message == message) {
            self.wrong_type(at, message, "give only what is there", write.to_owned());
        }
    }
}

/// The open type that this one is. Something that only has it inside is there in any case.
fn names_of(ty: &Type, names: &mut BTreeSet<String>) {
    if let Type::Param(one) = ty {
        names.insert(one.name.clone());
    }
}

/// A type and every one in it.
fn parts(ty: &Type) -> Vec<Type> {
    let mut all = Vec::new();
    ty.mapped(&mut |part| {
        all.push(part.clone());
        part
    });
    all
}
