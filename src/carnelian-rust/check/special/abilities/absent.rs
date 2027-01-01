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

/// What may be None and was given for an open type.
#[derive(Clone, Debug)]
pub struct Given {
    /// The function or the class.
    of: Key,
    name: String,
    ty: Type,
    /// Whether what the function takes and gives says already that it may be None there.
    says_so: bool,
    at: Span,
    /// What to write instead.
    write: String,
}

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

    /// The same for what a function takes and gives, or for the fields of a class.
    pub fn absent_head(&mut self, at: &Key, head: &Head) {
        let all = head.params.iter().map(|one| &one.ty).chain([&head.gives]);
        all.for_each(|ty| self.absent_in(at, ty));
    }

    /// Notes those of a type for whoever has it.
    fn absent_in(&mut self, at: &Key, ty: &Type) {
        let names = self.absent_names(ty);
        if !names.is_empty() {
            self.asks_none.entry(at.clone()).or_default().extend(names);
        }
    }

    /// The open types that may be None in this one, or that a class in it asks for.
    fn absent_names(&self, ty: &Type) -> BTreeSet<String> {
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
        names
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

    /// Notes what an open type of a function stands for in one call.
    pub fn is_never_absent(
        &mut self,
        key: &Key,
        head: &Head,
        one: &TypeParam,
        ty: &Type,
        at: Span,
    ) {
        let in_head = head.params.iter().map(|param| &param.ty).chain([&head.gives]);
        let in_head = in_head.fold(BTreeSet::new(), |mut all, ty| {
            all.extend(self.absent_names(ty));
            all
        });
        let says_so = in_head.contains(&one.name);

        let mut names = BTreeSet::new();
        names_of(ty, &mut names);
        if !names.is_empty() && (says_so || self.absent_of(key).contains(&one.name)) {
            self.asks_none.entry(self.at.clone()).or_default().extend(names);
        }

        if matches!(ty, Type::Maybe(_)) {
            let of = key.clone();
            let write = without_none(head, one);
            self.given_none.push(Given {
                of,
                name: one.name.clone(),
                ty: ty.clone(),
                says_so,
                at,
                write,
            });
        }
    }

    /// Notes a class as it is written somewhere, where one of its types may be None.
    pub fn notes_written(&mut self, ty: &Type, at: Span) {
        let Type::Class(class, args) = ty else { return };
        if !args.iter().any(|arg| matches!(arg, Type::Maybe(_))) {
            return;
        }

        let open = self.open_classes.get(&class.path).cloned().unwrap_or_default();
        for (one, arg) in open.iter().zip(args).filter(|(_, arg)| matches!(arg, Type::Maybe(_))) {
            self.given_none.push(Given {
                of: (None, class.path.clone()),
                name: one.name.clone(),
                ty: arg.clone(),
                says_so: false,
                at,
                write: format!("{}[{}]", short(&class.path), arg.bare()),
            });
        }
    }

    /// Says where something that may be None was given to what asks for it. That is known once all functions were
    /// checked, and a value of the whole file is made before any of them.
    pub fn none_is_told_apart(&mut self) {
        for one in std::mem::take(&mut self.given_none) {
            if one.says_so || self.absent_of(&one.of).contains(&one.name) {
                self.says_absent(one);
            }
        }
    }

    /// Says that a type may not be None, as the function or class could not tell that from nothing.
    fn says_absent(&mut self, one: Given) {
        let (of, name) = (short(&one.of.1), &one.name);
        let message = format!(
            "`{name}` of `{of}` cannot be {}: None already says in `{of}` that there is no `{name}`, and nobody could tell the two apart",
            one.ty
        );
        if !self.found.iter().any(|said| said.span == one.at && said.message == message) {
            self.wrong_type(one.at, message, "give only what is there", one.write);
        }
    }
}

/// How the values for an open type are written without the None ones.
fn without_none(head: &Head, one: &TypeParam) -> String {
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
    write.to_owned()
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
