//! Functions of crates in the words of the language, with the types that they leave open.

use crate::check::checker::{Checker, Head};
use crate::check::crates::traits::CLONE;
use crate::contracts::{crate_use, Use};
use crate::imports::{
    Closure, Receiver, RustType, Shape, Signature, BYTE_LIKE, PATH_LIKE, UNIT_ERROR,
};
use crate::program::{Mode, Param};
use crate::types::{Chosen, Foreign, Taken, Type, TypeParam};

/// The error that a program knows under a name of the language.
pub const IO_ERROR: &str = "std::io::Error";

/// Why a function cannot be called that has to do with an unknown type.
const NO_NAME: &str = "it has to do with a type that this cannot name";

/// What stands before the name of an open type of a crate, so that none of a program is meant.
const MARK: char = '~';

/// The name that an open type of a crate has here.
pub fn marked(name: &str) -> String {
    format!("{MARK}{name}")
}

/// What was chosen, by the names that the crate uses.
pub fn unmarked(chosen: &Chosen) -> Chosen {
    let own = chosen.iter().filter_map(|(name, ty)| Some((name.strip_prefix(MARK)?, ty)));
    own.map(|(name, ty)| (name.to_owned(), ty.clone())).collect()
}

/// A tuple struct that can expose a mutable field.
fn mutable_fields(made: &Foreign, sig: &Signature) -> bool {
    let mutable = |s: &Shape| matches!(s, Shape::List(_) | Shape::Type(..));
    made.args.iter().any(Type::can_change) || sig.params.iter().any(|(_, s)| s.has(&mutable))
}

impl Checker {
    /// The type of a crate with this path and these types in its brackets.
    pub fn rust_type(&self, path: &str, args: Vec<Type>) -> Option<Type> {
        if let Some(name) = self.class_names.get(path) {
            return Some(Type::Class(name.clone(), args));
        }
        if let Some(one) = self.enums.get(path) {
            return Some(Type::Enum(Box::new(one.clone())));
        }

        let one = self.type_at(path)?;
        if one.open.len() != args.len() && !(one.has_defaults && args.len() > one.open.len()) {
            return None;
        }

        let made = Foreign {
            stored: self.stored_fields(path, &args),
            path: one.path.clone(),
            borrows: super::projections::looks_into(one, &args),
            args,
            lifetimes: one.lifetimes,
            ..Foreign::default()
        };

        let ty = Type::Rust(Box::new(made.clone()));
        let is_clone = self.has_rust_trait(&ty, CLONE);
        let is_changed = |of: &Signature| {
            of.receiver == Some(Receiver::Changes)
                || !is_clone && of.receiver == Some(Receiver::UsesUp)
        };
        let own = one.functions.values().flatten().any(is_changed);
        let is_iterator = self.item_shape(&ty).is_some();

        let by_trait = || {
            // A method other than copying or an assignment operator.
            let traits = self.traits_of(&made).into_iter();
            let traits = traits.filter(|of| of != CLONE && !of.starts_with("std::ops::"));
            let mut functions = traits.filter_map(|of| self.trait_at(&of));
            functions.any(|all| all.values().flatten().any(is_changed))
        };

        let fields_change = one.tuple.as_deref().is_some_and(|sig| mutable_fields(&made, sig));

        let mutable = fields_change || own || self.is_split_half(&made) || by_trait();
        let can_change = !is_iterator && mutable;
        let is_found = ["std::cmp::Eq", "std::hash::Hash", CLONE];
        Some(Type::Rust(Box::new(Foreign {
            is_key: !can_change && is_found.iter().all(|of| self.has_rust_trait(&ty, of)),
            is_clone,
            is_copy: self.has_rust_trait(&ty, "std::marker::Copy"),
            can_change,
            ..made
        })))
    }

    /// The same type, where everything of a crate in it knows again what it can do.
    pub fn renewed(&self, ty: &Type) -> Type {
        ty.mapped(&mut |ty| match &ty {
            Type::Rust(one) if !one.args.is_empty() => {
                self.rust_type(&one.path, one.args.clone()).unwrap_or(ty)
            }
            _ => ty,
        })
    }

    /// The type of a copy, which can change even when the first one is only lent.
    pub fn of_its_own(&self, ty: &Type) -> Type {
        let own = |one: &Foreign| self.rust_type(&one.path, one.args.clone());
        match ty {
            Type::Rust(one) => own(one).unwrap_or(ty.clone()),
            Type::Maybe(inner) => self.of_its_own(inner).or_none(),
            ty => ty.clone(),
        }
    }

    /// The type of the language for one of Rust, if it has one. `chosen` says what open ones are.
    pub fn type_of_shape(&self, shape: &Shape, chosen: &Chosen) -> Option<Type> {
        let one = |shape: &Shape| self.type_of_shape(shape, chosen);
        let all = |shapes: &[Shape]| shapes.iter().map(one).collect::<Option<Vec<Type>>>();

        Some(match shape {
            Shape::Nothing => Type::None,
            Shape::Bool => Type::Bool,
            Shape::Float | Shape::SmallFloat => Type::Float,
            Shape::Int(_) => Type::Int,
            Shape::Path => self.rust_type("std::path::PathBuf", Vec::new())?,
            Shape::Text | Shape::OwnText | Shape::Char | Shape::EitherText => Type::Str,
            Shape::Bytes | Shape::OwnBytes | Shape::EitherBytes | Shape::Buffer => Type::Bytes,
            Shape::Array { .. } => Type::Bytes,
            Shape::TextMap => Type::Dict(Box::new(Type::Str), Box::new(Type::Str)),

            Shape::Items(item) | Shape::List(item) => Type::List(Box::new(one(item)?)),
            Shape::Maybe(inner) => one(inner)?.or_none(),
            Shape::Iterator(item) => {
                let (args, path) = (vec![one(item)?], "impl Iterator".to_owned());
                Type::Rust(Box::new(Foreign { path, args, borrows: true, ..Foreign::default() }))
            }

            Shape::Seen(inner) | Shape::Fallible(inner, _) => one(inner)?,
            Shape::Tuple(parts) => Type::Tuple(all(parts)?),
            Shape::Type(path, args) | Shape::TypeRef(path, args) | Shape::TypeMut(path, args) => {
                self.applied_type(path, args, chosen)?
            }

            Shape::MutBytes => self.writable_bytes()?,
            Shape::Open(name) | Shape::OpenRef(name) | Shape::OpenMut(name) => {
                chosen.get(name).cloned().unwrap_or_else(|| {
                    Type::Param(Box::new(TypeParam { name: marked(name), ..TypeParam::default() }))
                })
            }

            Shape::Handler(..) => return None,
            Shape::Function(closure) => {
                let takes = closure.takes.iter().map(|one| {
                    let ty = self.type_of_shape(one, chosen)?;
                    let is_open = matches!(one, Shape::OpenRef(_) | Shape::Seen(_));
                    Some(Taken { ty, is_open, is_own: one.is_kept() })
                });

                Type::Function(Box::new(crate::types::Signature {
                    takes: takes.collect::<Option<Vec<Taken>>>()?,
                    gives: one(&closure.gives)?,
                    raises: closure.raises.iter().map(|path| self.name_of(path)).collect(),
                    failure: closure.raises.clone(),
                }))
            }
        })
    }

    /// What a function takes and gives in the types of the language, or why it has none for that.
    pub fn head_of(&self, signature: &Signature, known: &Chosen) -> Result<Head, String> {
        let params = signature.params.iter().map(|(name, shape)| {
            let (mode, ty) = self.taken_as(signature, shape, known)?;

            Ok(Param::new(name, ty, mode))
        });
        let params = params.collect::<Result<Vec<Param>, String>>()?;

        let mut raises = Vec::new();
        if let Some(path) = &signature.raises {
            self.is_an_error(path, signature, known)?;
            raises.push(self.name_of(path));
        }

        let open = signature.open.iter().filter(|one| !known.contains_key(&one.name));
        let generics =
            open.map(|one| TypeParam { name: marked(&one.name), ..TypeParam::default() });
        Ok(Head {
            is_async: signature.is_async,
            written: params.iter().map(|one| format!("{}: {}", one.name, one.ty)).collect(),
            params,
            generics: generics.collect(),
            gives: self.type_of_shape(&signature.gives, known).ok_or(NO_NAME)?,
            raises,
            ..Head::default()
        })
    }

    /// How a parameter is taken, and its type.
    fn taken_as(
        &self,
        signature: &Signature,
        shape: &Shape,
        known: &Chosen,
    ) -> Result<(Mode, Type), String> {
        if let Shape::Function(one) = shape {
            can_be_written(one)?;
        }
        let ty = match shape {
            Shape::Path => Some(Type::Str),
            Shape::Type(path, args) if path == "std::ops::Range" => self.range_type(args, known),
            shape => self.type_of_shape(shape, known),
        }
        .ok_or(NO_NAME)?;

        let changes = signature.receiver == Some(Receiver::Changes);
        if changes && ty.foreign_in(|one| one.borrows).is_some() {
            let why = "it takes something that looks into something else, and keeps it";
            return Err(why.to_owned());
        }

        // Rust keeps what it does not only look at.
        let is_looked_at = |name: &String| {
            let mut open = signature.open.iter().filter(|one| one.name == *name);
            open.any(|one| one.traits.iter().any(|of| matches!(of.as_str(), PATH_LIKE | BYTE_LIKE)))
        };
        let mode = match shape {
            Shape::Open(name) if is_looked_at(name) => Mode::Read,
            _ if crate_use(shape) == Use::Change => Mode::Mutable,
            _ if shape.is_kept() => Mode::Take,
            _ => Mode::Read,
        };
        Ok((mode, ty))
    }

    /// Whether every owned instantiation can report its error directly to `or stop`.
    fn stoppable_error(&self, ty: &RustType) -> bool {
        let Some(api) = self.api(ty.path.split("::").next().unwrap()) else { return false };
        api.impls.iter().any(|rule| {
            let Shape::Type(name, args) = &rule.target else { return false };
            let general = name == &ty.path && args.iter().all(|arg| matches!(arg, Shape::Open(_)));
            let owned = |bound: &String| {
                matches!(bound.as_str(), "core::any::Any" | "std::any::Any" | "std::marker::Sized")
            };
            general
                && rule.of == "std::error::Error"
                && rule.open.iter().all(|arg| arg.traits.iter().all(owned))
        })
    }

    /// Checks that a function can fail with the type at this path.
    fn is_an_error(&self, path: &str, sig: &Signature, known: &Chosen) -> Result<(), String> {
        let concrete = self.local_error(path, &sig.error_args, known);
        if matches!(path, IO_ERROR | UNIT_ERROR | crate::imports::PANIC_ERROR) || concrete {
            return Ok(());
        }

        let ty = self.type_at(path);
        if ty.is_none() {
            let foreign = Foreign { path: path.to_owned(), ..Foreign::default() };
            if self.has_rust_trait(&Type::Rust(Box::new(foreign)), "std::error::Error") {
                if self.stops_here() {
                    return Ok(());
                }
                return Err(format!("`{path}` is not re-exported; handle it here with `or stop`"));
            }
        }

        if let Some(ty) =
            ty.filter(|one| !one.open.is_empty() && one.lifetimes == 0 && self.stoppable_error(one))
        {
            if self.stops_here() {
                return Ok(());
            }
            let name = &ty.path;
            return Err(format!("`{name}` has type parameters; handle it here with `or stop`"));
        }

        let is_error = ty
            .filter(|one| one.open.is_empty())
            .and_then(|one| self.rust_type(&one.path, Vec::new()));
        match (ty, is_error) {
            (Some(one), _) if one.lifetimes > 0 => {
                Err(format!("it fails with a `{path}`, which looks into something else"))
            }
            (_, Some(ty)) if self.has_rust_trait(&ty, "std::error::Error") => Ok(()),
            _ => Err(format!("it fails with a `{path}`, which is no error of Rust")),
        }
    }
}

/// Checks that a program can write a function that takes and gives this, without another number between.
fn can_be_written(one: &Closure) -> Result<(), String> {
    let is_other =
        |shape: &Shape| shape.has(&|one| one.converted() || matches!(one, Shape::TypeMut(..)));

    match one.takes.iter().chain([&one.gives]).any(is_other) {
        true => {
            Err("it calls a function with things that the language keeps in another way".to_owned())
        }
        false => Ok(()),
    }
}
