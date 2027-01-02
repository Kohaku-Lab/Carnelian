//! Initialization of named values containing thread-local handles.

use crate::homes::Home;
use crate::program::{Const, Expr, ExprKind, Program};
use crate::types::builtins::Function;
use crate::types::Type;

/// How a thread gets a local handle to the same immutable data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Initialization {
    /// A literal tree with no observable effects.
    Local,
    /// Data evaluated once and held independently by each reader.
    Data { ty: String, wrap: String },
    /// A handle that cannot leave the thread which initialized it.
    Bound,
}

/// The representation available for a constant with a local handle.
pub fn initialization(program: &Program, one: &Const) -> Initialization {
    if repeatable(program, &one.value) {
        return Initialization::Local;
    }

    let ty = &one.value.ty;
    let owned = super::abilities(program, ty, Home::Own);
    if !owned.send || !owned.clone || ty.has_own_parts() {
        return Initialization::Bound;
    }
    let wrap = match ty {
        Type::List(_) | Type::Set(_) | Type::Dict(..) => "crn::shared".to_owned(),
        Type::Class(name, _) if !name.is_error => format!("<{}>::from", super::stored(ty)),
        _ => return Initialization::Bound,
    };
    Initialization::Data { ty: super::rust(ty, Home::Own), wrap }
}

/// Literal data and operations with no observable effects beyond reading their inputs.
fn repeatable(program: &Program, value: &Expr) -> bool {
    use ExprKind::*;
    match &value.kind {
        Int(_) | BigInt(..) | Float(_) | Bool(_) | Text(_) | Bytes(_) | Nothing | Unit => true,
        Const(_) | ClassConst { by: None, .. } => true,

        Make { class, left_out, args } => {
            let mut classes = program.classes.iter().chain(&program.others);
            let Option::Some(owner) = classes.find(|c| c.name.path == *class) else {
                return false;
            };
            let defaults = left_out.iter().all(|&at| {
                let default = owner.fields.get(at).and_then(|field| field.default.as_ref());
                default.is_some_and(|one| repeatable(program, &one.value))
            });
            owner.maker.is_none() && defaults && args.iter().all(|arg| repeatable(program, arg))
        }

        Some(_) | Negate(_) | Narrowed(_) | Widened(_) | ToFloat(_) | Distinct(_) => {
            value.children().into_iter().all(|one| repeatable(program, one))
        }

        Arithmetic { .. }
        | Join { .. }
        | Repeat { .. }
        | Part { .. }
        | Field { .. }
        | Builtin { function: Function::Len, .. } => {
            value.children().into_iter().all(|one| repeatable(program, one))
        }

        List(_) | Tuple(_) | Set(_) | Dict(_) | Variant { .. } | Fixed(_) => {
            value.children().into_iter().all(|one| repeatable(program, one))
        }
        _ => false,
    }
}
