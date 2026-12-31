//! What the whole layout permits, including its fields and generic arguments.

use std::collections::{BTreeMap, BTreeSet};

use crate::homes::{is_object, Home};
use crate::program::Program;
use crate::types::{Chosen, Type};

/// Properties guaranteed by a Rust representation. `send` means safe to send without a loan.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Abilities {
    pub copy: bool,
    pub clone: bool,
    pub send: bool,
}

/// A plain value, with no dependencies on its owner.
const SCALAR: Abilities = Abilities { copy: true, clone: true, send: true };
/// One more pointer keeps an object on its thread.
const POINTER: Abilities = Abilities { copy: false, clone: true, send: false };

/// The abilities of a type in its home, with class and enum definitions from the program.
pub fn abilities(program: &Program, ty: &Type, home: Home) -> Abilities {
    let mut check = Check::new(program, false);
    match home {
        Home::View(_) => Abilities { send: false, ..SCALAR },
        Home::Change(_) => Abilities::default(),
        Home::Item => POINTER,
        Home::Shared => check.entry(ty),
        Home::Own | Home::Value => check.data(ty),
    }
}

/// Whether every thread of Python can use a stored value, where its pointers are those for Python.
pub fn goes_between_threads(program: &Program, ty: &Type) -> bool {
    Check::new(program, true).entry(ty).send
}

/// The definitions on the path to a field. A recursive edge adds no new requirements.
struct Check<'a> {
    program: &'a Program,
    active: BTreeSet<Type>,
    done: BTreeMap<Type, Abilities>,
    /// Whether the pointers are those that Python has, too, which go where their objects may.
    for_python: bool,
}

impl<'a> Check<'a> {
    /// A check that has seen nothing yet.
    fn new(program: &'a Program, for_python: bool) -> Self {
        Self { program, active: BTreeSet::new(), done: BTreeMap::new(), for_python }
    }

    /// A pointer to an object.
    fn pointer(&mut self, ty: &Type) -> Abilities {
        let stays = ty.key().is_some_and(|name| self.program.staying.contains(name));
        Abilities { send: self.for_python && !stays && self.data(ty).send, ..POINTER }
    }

    /// What a container, tuple or class holds in a particular position.
    fn entry(&mut self, ty: &Type) -> Abilities {
        match ty {
            Type::Class(name, _) if !name.is_error => self.pointer(ty),
            Type::List(_) | Type::Dict(..) | Type::Set(_) => self.pointer(ty),
            Type::Rust(_) if is_object(ty) => POINTER,
            _ => self.data(ty),
        }
    }

    /// Properties of an object with no outer shared pointer.
    fn data(&mut self, ty: &Type) -> Abilities {
        match ty {
            Type::Own(inner) | Type::Distinct(_, inner) => self.data(inner),
            Type::Maybe(inner) => self.entry(inner),
            Type::Tuple(parts) => together(parts.iter().map(|part| self.entry(part))),
            Type::Class(name, _) if name.is_error => {
                let send = !self.program.causes.local.contains_key(&name.path);
                Abilities { send, ..POINTER }
            }
            Type::Class(..) | Type::Enum(_) => self.named(ty),
            Type::Iterator(_) | Type::Function(_) | Type::Any(..) => POINTER,

            Type::List(item) | Type::Set(item) => Abilities { copy: false, ..self.entry(item) },
            Type::Dict(key, item) => {
                let both = together([self.entry(key), self.entry(item)]);
                Abilities { copy: false, ..both }
            }
            Type::Rust(one) => Abilities {
                copy: one.is_copy && !one.borrows,
                clone: (one.is_clone || one.is_copy) && !one.borrows,
                send: false,
            },

            Type::Str | Type::Bytes | Type::BigInt => Abilities { copy: false, ..SCALAR },
            Type::Int | Type::Float | Type::Bool | Type::Sized(_) | Type::None => SCALAR,
            Type::Param(arg) => Abilities { clone: !arg.can.stays, ..Abilities::default() },
            Type::Broken => Abilities::default(),
        }
    }

    /// Visit each concrete record once even when several variants contain it.
    fn named(&mut self, ty: &Type) -> Abilities {
        if let Some(&known) = self.done.get(ty) {
            return known;
        }
        if !self.active.insert(ty.clone()) {
            return SCALAR;
        }

        let known = match ty {
            Type::Class(name, args) => self.class(name, args),
            Type::Enum(one) => self.enumeration(&one.name, one.is_plain),
            _ => Abilities::default(),
        };
        self.done.insert(self.active.take(ty).unwrap_or_else(|| ty.clone()), known);
        known
    }

    /// A data class can cross a thread boundary only if all its instantiated fields can.
    fn class(&mut self, name: &str, args: &[Type]) -> Abilities {
        let mut classes = self.program.classes.iter().chain(&self.program.others);
        let Some(class) = classes.find(|one| one.name.path == name) else {
            return Abilities::default();
        };

        let params = class.generics.iter().map(|param| param.name.clone());
        let chosen: Chosen = params.zip(args.iter().cloned()).collect();
        let fields = class.fields.iter().map(|field| {
            if chosen.is_empty() {
                self.entry(&field.ty)
            } else {
                self.entry(&field.ty.with(&chosen))
            }
        });
        let all = together(fields);
        Abilities { copy: false, ..all }
    }

    /// An enum has to allow every alternative, including references inside its payloads.
    fn enumeration(&mut self, name: &str, plain: bool) -> Abilities {
        let mut enums = self.program.enums.iter().chain(&self.program.other_enums);
        let Some(one) = enums.find(|one| one.name == name) else {
            return Abilities::default();
        };

        let fields = one.variants.iter().flat_map(|variant| &variant.parts);
        let all = together(fields.map(|part| self.entry(&part.ty)));
        Abilities { copy: plain && all.copy, ..all }
    }
}

/// Only properties common to all parts hold for the whole.
fn together(parts: impl IntoIterator<Item = Abilities>) -> Abilities {
    parts.into_iter().fold(SCALAR, |all, part| Abilities {
        copy: all.copy && part.copy,
        clone: all.clone && part.clone,
        send: all.send && part.send,
    })
}
