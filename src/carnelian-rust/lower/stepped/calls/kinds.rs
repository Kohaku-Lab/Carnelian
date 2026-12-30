//! The value of the program that a call stands for.

use crate::lower::stepped::Stepped;
use crate::program::{ExprKind, Piece};
use crate::steps::{Does, Slot};
use crate::types::builtins::{Function, Method};
use crate::types::Type;

impl Stepped<'_, '_> {
    /// The value of the program that a call stands for.
    pub fn kind(&self, does: &Does, args: &[Slot], ty: &Type) -> Option<ExprKind> {
        let mut all = self.locals(args).into_iter();
        let mut one = || Box::new(all.next().unwrap_or_else(|| unreachable!("a missing value")));

        Some(match does {
            Does::Builtin(function) => {
                ExprKind::Builtin { function: *function, args: self.locals(args) }
            }
            Does::Part(method) => {
                ExprKind::Method { method: *method, of: one(), args: self.locals(&args[1..]) }
            }

            Does::Count => ExprKind::Builtin { function: Function::Len, args: self.locals(args) },
            Does::New { class, left_out } => ExprKind::Make {
                class: class.clone(),
                left_out: left_out.clone(),
                args: self.locals(args),
            },

            Does::Negate => ExprKind::Negate(one()),
            Does::Not => ExprKind::Not(one()),
            Does::Truth => ExprKind::Truth(one()),
            Does::Compute(op) => ExprKind::Arithmetic { op: *op, left: one(), right: one() },
            Does::Compare(op) => ExprKind::Compare { op: *op, left: one(), right: one() },
            Does::Join => ExprKind::Join { left: one(), right: one() },
            Does::Repeat => ExprKind::Repeat { of: one(), times: one() },
            Does::Contains => ExprKind::Contains { of: one(), item: one() },

            Does::Slice { has } => {
                let of = one();
                let [from, to, step] = has.map(|has| has.then(&mut one));
                ExprKind::Slice { of, from, to, step }
            }

            Does::Format(pieces) => {
                let pieces = pieces.iter().map(|piece| match piece {
                    Ok(text) => Piece::Text(text.clone()),
                    Err(spec) => Piece::Value { value: *one(), spec: spec.clone() },
                });
                ExprKind::Format(pieces.collect())
            }
            _ => return self.other_kind(does, args, ty),
        })
    }

    /// The same for questions about a type, and for what stands in few programs.
    fn other_kind(&self, does: &Does, args: &[Slot], ty: &Type) -> Option<ExprKind> {
        let one = || Box::new(self.local(args[0]));

        Some(match does {
            Does::Spread => ExprKind::Spread(self.locals(args)),
            Does::Options(reserved) => {
                ExprKind::Options { parts: self.locals(args), reserved: reserved.clone() }
            }

            Does::IsNone { is_not } => ExprKind::IsNone { of: one(), is_not: *is_not },
            Does::IsVariant(name) => ExprKind::IsVariant { of: one(), variant: name.clone() },
            Does::IsInstance(ty) => ExprKind::IsInstance { of: one(), target: ty.clone() },

            Does::As => {
                let of = one();
                match (&of.ty, ty) {
                    (_, Type::Distinct(..)) => ExprKind::Distinct(of),
                    (_, Type::Any(..)) => ExprKind::AsAny(of),
                    (_, Type::Sized(_)) => ExprKind::Narrowed(of),
                    (Type::Sized(_), _) => ExprKind::Widened(of),
                    _ => ExprKind::ToFloat(of),
                }
            }

            _ => return None,
        })
    }
}

/// Whether a function of the language gives an error where it has no value.
pub fn is_fallible(does: &Does, args: &[Slot], stepped: &Stepped<'_, '_>) -> bool {
    let is_text = |slot: &Slot| stepped.body.slots[*slot].ty == Type::Str;

    match does {
        Does::Builtin(Function::Int | Function::Float | Function::BigInt) => {
            args.first().is_some_and(is_text)
        }

        Does::Builtin(one) => matches!(
            one,
            Function::Input
                | Function::ReadBytes
                | Function::ReadText
                | Function::WriteBytes
                | Function::WriteText
        ),
        _ => false,
    }
}

/// Whether a method gives what is in something, which has its pointer already.
pub fn gives_an_item(does: &Does) -> bool {
    matches!(
        does,
        Does::Part(Method::Get | Method::Pop | Method::SetDefault | Method::PopItem)
            | Does::Builtin(Function::Min | Function::Max)
            | Does::Truth
    )
}
