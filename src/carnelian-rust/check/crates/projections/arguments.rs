//! Explicit Rust type arguments in positions that also have defaults.

use crate::check::checker::Checker;
use crate::check::crates::traits::shape_of;
use crate::imports::{Callable, RustType, Shape};
use crate::types::{Chosen, Foreign, Type};

/// An inherent method remains ahead of trait methods even if its exact form is unknown.
pub(in crate::check::crates) fn inherent(
    owner: &RustType,
    ty: &Foreign,
    name: &str,
) -> Option<Callable> {
    let signature = owner.functions.get(name)?;
    if ty.args.len() > owner.open.len() {
        return Some(Err(format!(
            "it is only known for the default type arguments of `{}`",
            ty.name()
        )));
    }
    Some(signature.clone())
}

/// Borrows carried by a value, including explicitly supplied trailing type parameters.
pub(in crate::check::crates) fn looks_into(one: &RustType, args: &[Type]) -> bool {
    one.lifetimes > 0 || borrows(args)
}

/// Whether an explicit argument requires its source to stay alive.
fn borrows(args: &[Type]) -> bool {
    args.iter().any(|t| t.foreign_in(|inner| inner.borrows).is_some())
}

impl Checker {
    /// A foreign type whose explicit arguments retain their Rust representations.
    pub(in crate::check::crates) fn applied_type(
        &self,
        path: &str,
        args: &[Shape],
        chosen: &Chosen,
    ) -> Option<Type> {
        let allocator = matches!(path, "alloc::vec::Vec" | "alloc::boxed::Box") && args.len() == 2;
        let exact = allocator
            || !args.is_empty()
                && self
                    .type_at(path)
                    .is_some_and(|one| args.len() > one.open.len() && one.has_defaults);
        let mut types = Vec::with_capacity(args.len());
        for arg in args {
            let ty = self.rust_argument(arg, chosen);
            let compound = matches!(arg, Shape::Tuple(_) | Shape::Maybe(_) | Shape::List(_));
            let borrowed = |s: &Shape| matches!(s, Shape::Text | Shape::Bytes | Shape::TypeRef(..));
            types.push(if exact || compound && arg.has(&borrowed) {
                explicit_argument(arg, ty)?
            } else {
                ty?
            });
        }

        if allocator {
            return Some(Type::Rust(Box::new(Foreign {
                path: path.replacen("alloc::", "std::", 1),
                borrows: borrows(&types),
                args: types,
                ..Default::default()
            })));
        }
        self.rust_type(path, types)
    }
}

/// An exact argument, including views that cannot become owned strings.
fn explicit_argument(shape: &Shape, ty: Option<Type>) -> Option<Type> {
    match shape {
        Shape::Type(path, args) if args.is_empty() && path == "std::alloc::System" => {
            Some(Type::Rust(Box::new(Foreign { path: path.clone(), ..Default::default() })))
        }
        Shape::Open(_) => ty,
        _ => ty.filter(|ty| shape_of(ty) == *shape),
    }
}
