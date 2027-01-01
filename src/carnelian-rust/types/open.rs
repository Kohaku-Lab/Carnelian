//! Types that are chosen where something is used, and the types of functions.

use std::collections::BTreeMap;
use std::fmt;

use crate::types::names::raising;
use crate::types::{Foreign, Type};

/// A type that a function or a class leaves open, such as the `T` of `list[T]`.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TypeParam {
    pub name: String,
    pub can: Can,
    /// The traits of the program that it has.
    pub traits: Vec<String>,
}

/// What the language itself can do with every type that may stand there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Can {
    /// `Ordered`: one comes before another.
    pub order: bool,
    /// `Key`: it can be the key of a dict.
    pub key: bool,
    /// `Shown`: it can be written as text.
    pub text: bool,
    /// `Equal`: two of them can be compared.
    pub equal: bool,
    /// Whether nobody keeps one, so that it may be something that cannot be copied.
    pub stays: bool,
}

/// What a function takes and gives, for a function that is a value.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Signature {
    pub takes: Vec<Taken>,
    pub gives: Type,
    /// The errors a caller must handle.
    pub raises: Vec<String>,
    /// The error type at the callback's declaration, including the defining file.
    pub failure: Option<String>,
}

impl Signature {
    /// Whether a callback takes the expected arguments and gives the expected value.
    pub fn fits(&self, expected: &Self) -> bool {
        let mut inputs = self.takes.iter().zip(&expected.takes);
        self.takes.len() == expected.takes.len()
            && inputs.all(|(given, wanted)| {
                (!given.mutable || wanted.mutable) && given.ty.takes(&wanted.ty)
            })
            && expected.gives.takes(&self.gives)
    }

    /// Whether a copy of something can have the same function. The library knows those that take up to four values,
    /// none of which says how long it lives.
    pub fn is_copied(&self) -> bool {
        let is_bound = |ty: &Type| matches!(ty, Type::Rust(one) if one.lifetimes > 0);
        self.takes.len() <= 4 && !self.takes.iter().any(|one| one.ty.has(&is_bound))
    }

    /// Only arguments passed by exclusive reference have to be reborrowed by an adapter.
    pub fn needs_adapter(&self, expected: &Self) -> bool {
        self.takes.iter().zip(&expected.takes).any(|(a, b)| a.exclusive() != b.exclusive())
    }

    /// Whether each callback permits exactly the other's errors, regardless of their order.
    pub fn same_errors(&self, other: &Self) -> bool {
        self.raises.len() == other.raises.len()
            && self.raises.iter().all(|e| other.raises.contains(e))
    }
}

impl fmt::Display for Signature {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let takes: Vec<_> = self
            .takes
            .iter()
            .map(|one| if one.mutable { format!("mutable {}", one.ty) } else { one.ty.to_string() })
            .collect();
        write!(out, "({})", takes.join(", "))?;
        if self.gives != Type::None {
            write!(out, " -> {}", self.gives)?;
        }
        out.write_str(&raising(&self.raises))
    }
}

/// One of the things that such a function takes.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Taken {
    pub ty: Type,
    /// Whether the caller grants permission to change this argument.
    pub mutable: bool,
    /// Whether whoever calls the function left the type open, so that even a small value is lent.
    pub is_open: bool,
    /// Whether the value comes along for good, as only a function for a crate gets it.
    pub is_own: bool,
}

impl Taken {
    /// An error is not behind a shared handle, so changing it takes a mutable borrow.
    pub fn exclusive(&self) -> bool {
        self.mutable && matches!(&self.ty, Type::Class(name, _) if name.is_error)
    }
}

/// The types that stand for open ones, by their names.
pub type Chosen = BTreeMap<String, Type>;

impl Can {
    /// The names of all of them, as a program writes them.
    pub const NAMES: [&'static str; 4] = ["Equal", "Key", "Ordered", "Shown"];

    /// Notes one by its name. Gives whether there is one.
    pub fn learn(&mut self, name: &str) -> bool {
        match name {
            "Equal" => self.equal = true,
            // What has an order, or is found in a dict, can be compared as well.
            "Key" => (self.key, self.equal) = (true, true),
            "Ordered" => (self.order, self.equal) = (true, true),
            "Shown" => self.text = true,
            _ => return false,
        }
        true
    }

    /// Whether nothing of such a type ever changes, since no list and no object can do this.
    pub fn is_fixed(self) -> bool {
        self.key
    }
}

impl Type {
    /// A shared container may acquire another callback through either of its names.
    pub(super) fn stores(&self, given: &Type) -> bool {
        let mutable = |ty: &Type| matches!(ty, Type::Function(sig) if sig.takes.iter().any(|arg| arg.mutable));
        self.takes(given) && (!(self.has(&mutable) || given.has(&mutable)) || given.takes(self))
    }

    /// The same type, with `change` done to every type that it is written with, and to it at last.
    pub fn mapped(&self, change: &mut dyn FnMut(Type) -> Type) -> Type {
        let mut one = |ty: &Type| Box::new(ty.mapped(change));

        let ty = match self {
            Type::List(item) => Type::List(one(item)),
            Type::Set(item) => Type::Set(one(item)),
            Type::Maybe(inner) => Type::Maybe(one(inner)),
            Type::Own(inner) => Type::Own(one(inner)),
            Type::Dict(key, value) => Type::Dict(one(key), one(value)),
            Type::Tuple(parts) => Type::Tuple(parts.iter().map(|part| *one(part)).collect()),

            Type::Class(name, args) => {
                Type::Class(name.clone(), args.iter().map(|arg| *one(arg)).collect())
            }
            Type::Rust(of) => {
                let args = of.args.iter().map(|arg| *one(arg)).collect();
                Type::Rust(Box::new(Foreign { args, ..(**of).clone() }))
            }

            Type::Iterator(signature) => Type::Iterator(Box::new(Signature {
                gives: *one(&signature.gives),
                ..(**signature).clone()
            })),

            Type::Function(signature) => {
                let takes = signature.takes.iter();
                let takes = takes.map(|taken| Taken { ty: *one(&taken.ty), ..taken.clone() });
                Type::Function(Box::new(Signature {
                    takes: takes.collect(),
                    gives: *one(&signature.gives),
                    ..(**signature).clone()
                }))
            }
            ty => ty.clone(),
        };
        change(ty)
    }

    /// The same type, with what was chosen for the open ones in it.
    pub fn with(&self, chosen: &Chosen) -> Type {
        if chosen.is_empty() {
            return self.clone();
        }

        self.mapped(&mut |ty| match &ty {
            Type::Param(one) => chosen.get(&one.name).cloned().unwrap_or(ty),
            // Something that is not None already does not become so twice.
            Type::Maybe(inner) if matches!(**inner, Type::Maybe(_)) => (**inner).clone(),
            _ => ty,
        })
    }

    /// Whether one of these open types is in it.
    pub fn is_open_in(&self, names: &[String]) -> bool {
        self.has(&|ty| matches!(ty, Type::Param(one) if names.contains(&one.name)))
    }

    /// Notes what the open types `names` in it stand for, where a value of type `given` is taken. What
    /// is known already stays.
    pub fn learn(&self, given: &Type, names: &[String], chosen: &mut Chosen) {
        match (self, given) {
            (_, Type::Broken) | (_, Type::None) => {}
            (Type::Param(one), given) if names.contains(&one.name) => {
                chosen.entry(one.name.clone()).or_insert_with(|| given.clone());
            }

            (Type::Maybe(inner), Type::Maybe(given)) | (Type::Own(inner), Type::Own(given)) => {
                inner.learn(given, names, chosen)
            }
            (Type::Maybe(inner), given) => inner.learn(given, names, chosen),
            (Type::List(item), Type::List(given)) => item.learn(given, names, chosen),
            (Type::Set(item), Type::Set(given)) => item.learn(given, names, chosen),
            (Type::Dict(key, value), Type::Dict(given_key, given)) => {
                key.learn(given_key, names, chosen);
                value.learn(given, names, chosen);
            }

            (Type::Tuple(parts), Type::Tuple(given))
            | (Type::Class(_, parts), Type::Class(_, given)) => {
                let parts = parts.iter().zip(given);
                parts.for_each(|(part, given)| part.learn(given, names, chosen));
            }

            (Type::Rust(one), Type::Rust(given)) if one.path == given.path => {
                let args = one.args.iter().zip(&given.args);
                args.for_each(|(arg, given)| arg.learn(given, names, chosen));
            }

            (Type::Iterator(one), Type::Iterator(given)) => {
                one.gives.learn(&given.gives, names, chosen);
            }
            (Type::Function(one), Type::Function(given)) => {
                for (taken, given) in one.takes.iter().zip(&given.takes) {
                    taken.ty.learn(&given.ty, names, chosen);
                }

                // A callback returning Rust unit supplies a concrete result type, not a missing value.
                if let (Type::Param(result), Type::None) = (&one.gives, &given.gives) {
                    if result.name.starts_with('~') && names.contains(&result.name) {
                        chosen.entry(result.name.clone()).or_insert(Type::None);
                    }
                }
                one.gives.learn(&given.gives, names, chosen);
            }
            _ => {}
        }
    }
}
