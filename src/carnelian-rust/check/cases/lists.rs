//! Cases for what is in a list, and for values that are written out.

use crate::check::cases::parts::Found;
use crate::check::checker::Checker;
use crate::diagnostics::Kind;
use crate::program::{Case, Expr, ExprKind, VarId};
use crate::syntax::tree::{self, CaseKind};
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

/// The case for a value that is written out.
pub fn written(value: &Expr) -> Option<Case> {
    Some(match &value.kind {
        ExprKind::Int(number) => Case::Int(*number),
        ExprKind::Float(number) => Case::Float(*number),
        ExprKind::Bool(one) => Case::Bool(*one),
        ExprKind::Text(text) => Case::Text(text.clone()),
        ExprKind::Bytes(bytes) => Case::Bytes(bytes.clone()),
        ExprKind::Widened(inner) | ExprKind::Narrowed(inner) => return written(inner),
        ExprKind::ToFloat(inner) => match written(inner)? {
            Case::Int(number) => Case::Float(number as f64),
            _ => return None,
        },

        ExprKind::Negate(inner) => match written(inner)? {
            Case::Int(number) => Case::Int(-number),
            Case::Float(number) => Case::Float(-number),
            _ => return None,
        },
        _ => return None,
    })
}
