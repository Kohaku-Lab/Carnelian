//! Types of slots, parameters, fields and collection entries.

use crate::homes::{is_object, Home, Layer};
use crate::layout::wrapping::collection;
use crate::program::{Mode, Param};
use crate::types::rust::{module_path, reference, rust_ident, RustKind};
use crate::types::{is_of_project, short, ClassName, Foreign, Signature, Taken, Type};

/// The name of an item in the module that declares it.
pub(super) fn qualified(path: &str, name: String) -> String {
    match path.rsplit_once("::") {
        None => name,
        Some((prefix, _)) => format!("{}::{name}", module_path(prefix)),
    }
}

/// The Rust path to a named type.
pub fn type_name(path: &str) -> String {
    qualified(path, rust_ident(short(path), RustKind::Type))
}

/// A class's data or the handle to it. An error has only the data.
pub fn class_name(name: &ClassName, home: Home) -> String {
    let pointer =
        matches!(home, Home::Shared | Home::View(Layer::Pointer) | Home::Change(Layer::Pointer));
    let ident = if pointer && !name.is_error && !is_of_project(name) {
        reference(short(name))
    } else {
        name.rust.clone()
    };
    qualified(name, ident)
}

/// The type of a field or an element, without any inference about its uses.
pub fn stored(ty: &Type) -> String {
    rust(ty, Home::Shared)
}

/// The type of plain data: containers through and through, without a pointer.
pub fn data(ty: &Type) -> String {
    match ty {
        Type::List(item) => format!("Vec<{}>", data(item)),
        Type::Dict(key, item) => format!("carnelian_std::Dict<{}, {}>", stored(key), data(item)),
        Type::Set(item) => format!("carnelian_std::Set<{}>", stored(item)),
        Type::Maybe(inner) => format!("Option<{}>", data(inner)),
        Type::Tuple(parts) => {
            format!("({})", parts.iter().map(|one| data(one) + ",").collect::<String>())
        }
        _ => stored(ty),
    }
}

/// A borrowed collection with one cell type chosen by its caller.
pub fn cells(one: &Param) -> String {
    let mutable = one.mode == Mode::Mutable;
    let cell = |item: &Type| format!("impl carnelian_std::own::Cell<{}>", rust(item, Home::Own));
    match &one.ty {
        Type::List(item) if mutable => format!("&mut Vec<{}>", cell(item)),
        Type::List(item) => format!("&[{}]", cell(item)),
        Type::Dict(key, item) => {
            let prefix = if mutable { "&mut " } else { "&" };
            format!("{prefix}carnelian_std::Dict<{}, {}>", stored(key), cell(item))
        }
        _ => parameter(one),
    }
}

/// The public type of an argument, fixed by its declaration.
pub fn parameter(one: &Param) -> String {
    // An error is a value, and has no cell that could let it change.
    let is_error = matches!(&one.ty, Type::Class(name, _) if name.is_error);
    let home = match one.mode {
        Mode::Take if one.ty.can_be_own() => Home::Own,
        Mode::Mutable if one.is_view || is_error => Home::Change(Layer::Data),
        _ if one.is_view => Home::View(Layer::Data),
        _ if one.is_open => Home::View(Layer::Pointer),
        _ => input(&one.ty),
    };
    rust(&one.ty, home)
}

/// The home of an argument when the signature says nothing about it.
fn input(ty: &Type) -> Home {
    match ty {
        Type::Str | Type::Bytes => Home::View(Layer::Data),
        ty if ty.is_plain() => Home::Value,
        _ => Home::View(Layer::Pointer),
    }
}

/// The Rust type of one slot. Each contained object has its own storage decision.
pub fn rust(ty: &Type, home: Home) -> String {
    match home {
        Home::View(layer) => borrow(ty, layer, false),
        Home::Change(layer) => borrow(ty, layer, true),
        Home::Shared => value(ty, true),
        Home::Own if matches!(ty, Type::Maybe(_)) => format!("Option<{}>", value(ty.bare(), false)),
        Home::Value | Home::Own => value(ty, false),
        // What it is made of depends on where it stands.
        Home::Item => "_".to_owned(),
    }
}

/// What a reference points to, including the slice forms of read-only inputs.
fn borrow(ty: &Type, layer: Layer, mutable: bool) -> String {
    let prefix = if mutable { "&mut " } else { "&" };
    let target = match (layer, mutable, ty) {
        (Layer::Pointer, _, _) => stored(ty),
        (_, false, Type::Str) => "str".to_owned(),
        (_, false, Type::Bytes) => "[u8]".to_owned(),
        (_, false, Type::List(item)) => format!("[{}]", stored(item)),
        (_, _, Type::Any(name)) => format!("dyn {}", type_name(name)),
        (_, _, Type::Function(one)) => callback(one),
        _ => value(ty, false),
    };
    format!("{prefix}{target}")
}

/// The outer layer of a value and the representation of every entry in it.
fn value(ty: &Type, pointer: bool) -> String {
    let data = match ty {
        Type::List(item) => format!("Vec<{}>", stored(item)),
        Type::Dict(key, item) => format!("carnelian_std::Dict<{}, {}>", stored(key), stored(item)),
        Type::Set(item) => format!("carnelian_std::Set<{}>", stored(item)),
        Type::Rust(one) if pointer && is_object(ty) => foreign(one),
        Type::Rust(one) => return foreign(one),

        Type::Class(name, _) if ty.error_family().is_some() => return name.path.clone(),
        Type::Class(name, args) if is_of_project(name) || name.path == Type::TEMPLATE => {
            applied(class_name(name, Home::Own), args.iter().map(stored))
        }
        Type::Class(name, args) => {
            let home = if pointer { Home::Shared } else { Home::Own };
            return applied(class_name(name, home), args.iter().map(stored));
        }
        _ => return fixed(ty),
    };

    if pointer {
        collection(ty, &data)
    } else {
        data
    }
}

/// Values whose outer layout needs no mutable cell.
fn fixed(ty: &Type) -> String {
    match ty {
        Type::Int => "i64".to_owned(),
        Type::BigInt => "carnelian_std::bigint::BigInt".to_owned(),
        Type::Float => "f64".to_owned(),
        Type::Bool => "bool".to_owned(),
        Type::Str => "String".to_owned(),
        Type::Bytes => "Vec<u8>".to_owned(),
        Type::Sized(size) => size.name().to_owned(),

        Type::Distinct(name, _) => type_name(name),
        Type::Enum(one) => type_name(&one.name),
        Type::Param(one) if one.name == "Self" => "Self".to_owned(),
        Type::Param(one) => rust_ident(&one.name, RustKind::TypeParam),

        Type::Any(name) => format!("std::rc::Rc<dyn {}>", type_name(name)),
        Type::Function(one) => format!("std::rc::Rc<{}>", callback(one)),
        Type::Iterator(one) => {
            let item = stored(&one.gives);
            match &one.failure {
                Some(error) => format!("carnelian_std::Iterating<{item}, {}>", type_name(error)),
                None => format!("carnelian_std::PlainIter<{item}>"),
            }
        }

        Type::Maybe(inner) => format!("Option<{}>", stored(inner)),
        Type::Tuple(parts) => {
            let items = parts.iter().map(stored).collect::<Vec<_>>().join(", ");
            if parts.len() == 1 {
                format!("({items},)")
            } else {
                format!("({items})")
            }
        }

        Type::Own(inner) => rust(inner, Home::Own),
        Type::None => "()".to_owned(),
        Type::Broken => "_".to_owned(),
        _ => unreachable!("a mutable outer layer has its own representation"),
    }
}

/// A name with its type arguments, omitting empty brackets.
pub(crate) fn applied(name: String, arguments: impl Iterator<Item = String>) -> String {
    let items = arguments.collect::<Vec<_>>().join(", ");
    if items.is_empty() {
        name
    } else {
        format!("{name}<{items}>")
    }
}

/// Rust generic fields retain the pointer; other type arguments denote their data.
fn foreign(one: &Foreign) -> String {
    if one.path == "<with>::Exception" {
        return "&dyn std::error::Error".to_owned();
    }
    let lifetimes = (0..one.lifetimes).map(|_| "'_".to_owned());
    let args = one.args.iter().enumerate().map(|(at, ty)| {
        if one.stored.contains(&at) {
            stored(ty)
        } else {
            rust(ty, Home::Own)
        }
    });
    applied(one.path.clone(), lifetimes.chain(args))
}

/// What a callable object receives at one position.
pub fn argument(arg: &Taken) -> String {
    let home = if arg.exclusive() {
        Home::Change(Layer::Data)
    } else if arg.is_own {
        Home::Own
    } else if arg.is_open {
        Home::View(Layer::Pointer)
    } else {
        input(&arg.ty)
    };
    rust(&arg.ty, home)
}

/// A stored callback whose captures are safe to keep and use from other threads.
pub fn thread_callback(one: &Signature) -> String {
    format!("std::sync::Arc<{} + std::marker::Send + std::marker::Sync>", callback(one))
}

/// A callable object with the same argument convention as a named function.
fn callback(one: &Signature) -> String {
    let args = one.takes.iter().map(argument);
    let args = args.collect::<Vec<_>>().join(", ");
    let result = stored(&one.gives);
    match &one.failure {
        Some(error) => format!("dyn Fn({args}) -> Result<{result}, {}>", type_name(error)),
        None if one.gives == Type::None => format!("dyn Fn({args})"),
        None => format!("dyn Fn({args}) -> {result}"),
    }
}
