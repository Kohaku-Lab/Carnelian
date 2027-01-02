//! Cases for what is in a list, and for values that are written out.

use crate::check::cases::parts::Found;
use crate::check::checker::Checker;
use crate::check::values::kept_in;
use crate::diagnostics::Kind;
use crate::program::{Case, Expr, ExprKind, VarId};
use crate::syntax::tree::{self, CaseKind};
use crate::types::builtins::Function;
use crate::types::Type;

impl Checker {
    /// Cases for the items of a list.
    pub fn list_case(&mut self, all: &[tree::Case], item: &Type, found: &mut Found) -> Case {
        let mut sides = (Vec::new(), None, Vec::new());

        for one in all {
            if let CaseKind::Rest(name) = &one.kind {
                if sides.1.is_some() {
                    self.wrong(Kind::Syntax, one.span, "there can be one `*` in a list of cases");
                }
                let name = name.as_ref();
                sides.1 = Some(name.map(|name| self.rest(name, item, found)));
                continue;
            }

            let was_inside = std::mem::replace(&mut found.is_inside, true);
            let made = self.case(one, item, found);
            found.is_inside = was_inside;
            if sides.1.is_none() { &mut sides.0 } else { &mut sides.2 }.push(made);
        }

        Case::List { before: sides.0, rest: sides.1, after: sides.2 }
    }

    /// The variable for the items that the other cases leave, which is a new list.
    fn rest(&mut self, name: &tree::Name, item: &Type, found: &mut Found) -> VarId {
        let ty = Type::List(Box::new(item.clone()));
        self.name_for(name, &ty, None, found)
    }
}

/// A single key for equal integers regardless of width, base or sign spelling.
fn integer(value: &Expr) -> Option<String> {
    match &value.kind {
        ExprKind::Int(number) => Some(number.to_string()),
        ExprKind::BigInt(digits, base) => decimal(digits, *base),
        ExprKind::Builtin { function: Function::BigInt, args } => integer(args.first()?),
        ExprKind::Widened(inner) | ExprKind::Narrowed(inner) => integer(inner),

        ExprKind::Negate(inner) => {
            let digits = integer(inner)?;
            Some(match digits.strip_prefix('-') {
                Some(abs) => abs.to_owned(),
                None if digits == "0" => digits,
                None => format!("-{digits}"),
            })
        }
        _ => None,
    }
}

/// The decimal spelling of a checked literal outside the native range, without losing high bits.
fn decimal(digits: &str, base: u32) -> Option<String> {
    if base == 10 {
        return Some(digits.to_owned());
    }
    let (sign, magnitude) = digits.strip_prefix('-').map_or(("", digits), |n| ("-", n));
    let mut chunks = vec![0_u32];
    for digit in magnitude.chars() {
        let mut carry = digit.to_digit(base)?;
        for part in &mut chunks {
            let next = *part * base + carry;
            *part = next % 100_000_000;
            carry = next / 100_000_000;
        }

        if carry != 0 {
            chunks.push(carry);
        }
    }
    let mut text = format!("{sign}{}", chunks.pop()?);
    for chunk in chunks.iter().rev() {
        text.push_str(&format!("{chunk:08}"));
    }
    Some(text)
}

/// The case for a value that is written out.
pub fn written(value: &Expr) -> Option<Case> {
    Some(match &value.kind {
        ExprKind::Int(number) => Case::Int(*number),
        ExprKind::BigInt(..) | ExprKind::Builtin { function: Function::BigInt, .. } => {
            Case::Compared { value: Box::new(value.clone()), key: integer(value) }
        }

        ExprKind::Float(number) => Case::Float(*number),
        ExprKind::Bool(one) => Case::Bool(*one),
        ExprKind::Text(text) => Case::Text(text.clone()),
        ExprKind::Bytes(bytes) => Case::Bytes(bytes.clone()),

        ExprKind::Widened(inner) => return written(inner),
        ExprKind::Narrowed(inner) => {
            let Type::Sized(size) = value.ty else { return None };
            match kept_in(&inner.kind, size)? {
                ExprKind::Float(n) => Case::Float(n),
                ExprKind::Int(n) => Case::Int(n),
                _ => return None,
            }
        }

        ExprKind::ToFloat(inner) => match written(inner)? {
            Case::Int(number) => Case::Float(number as f64),
            _ => return None,
        },

        ExprKind::Negate(_) if value.ty == Type::BigInt => {
            Case::Compared { value: Box::new(value.clone()), key: integer(value) }
        }
        ExprKind::Negate(inner) => match written(inner)? {
            Case::Int(number) => Case::Int(number.checked_neg()?),
            Case::Float(number) => Case::Float(-number),
            _ => return None,
        },
        _ => return None,
    })
}
