//! Cases for what is in a list, and for values that are written out.

use crate::check::cases::parts::Found;
use crate::check::checker::Checker;
use crate::check::sharing::{Node, Nodes, Site, Step};
use crate::diagnostics::Kind;
use crate::program::{Case, Expr, ExprKind, VarId};
use crate::syntax::tree::{self, CaseKind};
use crate::types::Type;

/// The `part` of a site for a list of what a case leaves.
const REST: usize = 30;

impl Checker {
    /// Cases for the items of a list.
    pub fn list_case(&mut self, all: &[tree::Case], item: &Type, found: &mut Found) -> Case {
        let lists = found.nodes.clone();
        let mut sides = (Vec::new(), None, Vec::new());

        for one in all {
            if let CaseKind::Rest(name) = &one.kind {
                if sides.1.is_some() {
                    self.wrong(Kind::Syntax, one.span, "there can be one `*` in a list of cases");
                }
                let name = name.as_ref();
                sides.1 = Some(name.map(|name| self.rest(name, item, &lists, found)));
                continue;
            }

            let items = self.state.heap.step(&lists, &Step::Item);
            let twice = &self.state.heap.twice;
            let is_free = |node: &&Node| !found.named.contains(*node) || twice.contains(*node);
            found.nodes = items.iter().filter(is_free).cloned().collect();
            let was_inside = std::mem::replace(&mut found.is_inside, true);
            let made = self.case(one, item, found);
            found.is_inside = was_inside;
            if sides.1.is_none() { &mut sides.0 } else { &mut sides.2 }.push(made);
        }

        Case::List { before: sides.0, rest: sides.1, after: sides.2 }
    }

    /// The variable for the items that the other cases leave, which is a new list.
    fn rest(&mut self, name: &tree::Name, item: &Type, lists: &Nodes, found: &mut Found) -> VarId {
        let ty = Type::List(Box::new(item.clone()));
        let node = Node::made(Site::new(name.span, REST), ty.clone());
        self.new_from(&node, std::slice::from_ref(lists));

        found.nodes = Nodes::from([node]);
        let var = self.name_for(name, &ty, None, found);
        self.state.heap.vars[var].clone_from(&found.nodes);
        var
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
