//! Types.

use crate::lower::names::{data_name, handle_name, path, type_name};
use crate::program::{by_steps, Mode};
use crate::types::Type;

/// The owner of an associated call, including any defaulted type arguments.
pub fn owner(path: &str, args: Option<&[Type]>) -> String {
    match args {
        None => path.to_owned(),
        Some([]) => format!("<{path}>"),
        Some(args) => {
            format!("{path}::<{}>", args.iter().map(inside).collect::<Vec<_>>().join(", "))
        }
    }
}

/// The types behind a crate function's name, or nothing where Rust finds out all of them.
pub fn crate_arguments(types: &[Option<Type>]) -> String {
    if types.is_empty() {
        return String::new();
    }
    let show = |ty: &Option<Type>| ty.as_ref().map_or("_".to_owned(), handed_over);
    let types: Vec<String> = types.iter().map(show).collect();
    format!("::<{}>", types.join(", "))
}

/// The Rust type of a value somebody owns.
pub fn owned(ty: &Type) -> String {
    let inside = inside(ty);
    match by_steps() && crate::lower::stepped::is_shared(ty) {
        true if ty.has_own_parts() => {
            format!("std::rc::Rc<carnelian_std::own::Root<{inside}>>")
        }
        true => format!("std::rc::Rc<std::cell::RefCell<{inside}>>"),
        false => inside,
    }
}

/// The same without the pointer that everybody who has the value shares.
fn inside(ty: &Type) -> String {
    match ty {
        Type::Int => "i64".to_owned(),
        Type::BigInt => "carnelian_std::bigint::BigInt".to_owned(),
        Type::Float => "f64".to_owned(),
        Type::Bool => "bool".to_owned(),
        Type::Str => "String".to_owned(),
        Type::Bytes => "Vec<u8>".to_owned(),
        Type::Sized(size) => size.name().to_owned(),

        Type::List(item) => format!("Vec<{}>", owned(item)),
        Type::Set(item) => format!("carnelian_std::Set<{}>", owned(item)),
        Type::Tuple(parts) => match parts.as_slice() {
            [only] => format!("({},)", owned(only)),
            parts => format!("({})", parts.iter().map(owned).collect::<Vec<_>>().join(", ")),
        },

        Type::Dict(key, value) => {
            format!("carnelian_std::Dict<{}, {}>", owned(key), owned(value))
        }

        Type::Class(name, args) if args.is_empty() => handle_name(name),
        Type::Class(name, args) => {
            let args: Vec<String> = args.iter().map(owned).collect();
            format!("{}<{}>", handle_name(name), args.join(", "))
        }

        Type::Param(one) if one.name == "Self" => "Self".to_owned(),
        Type::Param(one) => type_name(&one.name),
        Type::Any(name, is_class) => format!("Box<dyn {}>", any_name(name, *is_class)),
        Type::Function(_) if by_steps() => format!("std::rc::Rc<{}>", callback(ty)),
        Type::Function(_) => format!("std::sync::Arc<{} + Send + Sync>", callback(ty)),

        Type::Enum(one) => type_name(&one.name),
        Type::Distinct(name, _) => type_name(name),
        Type::Rust(one) if one.args.is_empty() => one.path.clone(),
        Type::Rust(one) => {
            let parameter =
                |(at, ty)| if one.stored.contains(&at) { owned(ty) } else { inside(ty) };
            let args: Vec<String> = one.args.iter().enumerate().map(parameter).collect();
            format!("{}<{}>", one.path, args.join(", "))
        }

        Type::Maybe(inner) => format!("Option<{}>", owned(inner)),
        Type::Own(inner) => itself(inner),
        Type::None => "()".to_owned(),
        Type::Broken => unreachable!("a program with a mistake is not lowered"),
    }
}

/// The Rust type of what stands right inside of something else.
pub fn itself(ty: &Type) -> String {
    match ty {
        Type::Class(name, args) if args.is_empty() => data_name(name),
        Type::Class(name, args) => {
            let args: Vec<String> = args.iter().map(owned).collect();
            format!("{}<{}>", data_name(name), args.join(", "))
        }
        ty => inside(ty),
    }
}

/// The name of the trait behind `any of`. A class has one of its own.
pub fn any_name(of: &str, is_class: bool) -> String {
    match is_class {
        true => path(of, |text| match text.strip_prefix('_') {
            Some(rest) => format!("_Any{rest}"),
            None => format!("Any{text}"),
        }),
        false => type_name(of),
    }
}

/// Whether an object lends a field of this type as a part of a text or a list.
pub fn is_part(ty: &Type) -> bool {
    matches!(ty, Type::Str | Type::Bytes | Type::List(_))
}

/// The Rust type of a parameter that is only read.
pub fn read(ty: &Type) -> String {
    match ty {
        Type::List(_) | Type::Rust(_) | Type::Maybe(_) if by_steps() && !ty.is_plain() => {
            format!("&{}", owned(ty))
        }
        Type::Str => "&str".to_owned(),
        Type::Bytes => "&[u8]".to_owned(),

        Type::Maybe(inner) if !inner.is_plain() => format!("Option<{}>", read(inner)),
        Type::List(item) => format!("&[{}]", owned(item)),
        Type::Rust(_) => format!("&{}", owned(ty)),
        Type::Any(name, is_class) => format!("&dyn {}", any_name(name, *is_class)),
        Type::Function(_) if !by_steps() => format!("&{}", callback(ty)),

        ty if !ty.is_plain() => format!("&{}", owned(ty)),
        _ => owned(ty),
    }
}

/// The callable behind a stored function or a borrowed one.
fn callback(ty: &Type) -> String {
    let Type::Function(one) = ty else { unreachable!() };
    let takes = one.takes.iter().map(|taken| match taken.is_open {
        true => format!("&{}", owned(&taken.ty)),
        false => read(&taken.ty),
    });
    let takes = takes.collect::<Vec<_>>().join(", ");
    let gives = match &one.gives {
        Type::None => String::new(),
        ty => format!(" -> {}", owned(ty)),
    };
    format!("dyn Fn({takes}){gives}")
}

/// The Rust type of a result that looks at what the function was given.
pub fn lent(ty: &Type, is_list: bool) -> String {
    match ty {
        Type::List(item) if is_list => format!("Vec<{}>", read(item)),
        ty => read(ty),
    }
}

/// The Rust type of a result that is `own`: the thing itself, and no pointer to it.
pub fn handed_over(ty: &Type) -> String {
    match ty.can_be_own() || ty.has_own_parts() || matches!(ty, Type::Tuple(_)) {
        true => itself(ty),
        false => owned(ty),
    }
}

/// The Rust type of a parameter that is a `view`: what is in the object, and not a pointer to it.
pub fn viewed(ty: &Type, mode: Mode) -> String {
    match (mode, ty) {
        (Mode::Mutable, _) => format!("&mut {}", itself(ty)),
        (_, Type::List(item)) => format!("&[{}]", owned(item)),
        _ => format!("&{}", itself(ty)),
    }
}

/// The Rust type of a parameter.
pub fn param(ty: &Type, mode: Mode) -> String {
    match (mode, ty) {
        (Mode::Take, _) if by_steps() && ty.can_be_own() => itself(ty),
        _ if by_steps() => read(ty),
        (Mode::Read, _) => read(ty),
        (Mode::Mutable, Type::Any(name, is_class)) => {
            format!("&mut dyn {}", any_name(name, *is_class))
        }
        (Mode::Mutable, _) => format!("&mut {}", owned(ty)),
        (Mode::Take, _) => owned(ty),
    }
}
