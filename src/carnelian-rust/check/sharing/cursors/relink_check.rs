//! Heap checking for verified in-place linked-list relinking loops.

use crate::check::checker::Checker;
use crate::check::flow::canonical_place;
use crate::check::sharing::cursors::relink::{while_some_place, RelinkSpec};
use crate::check::sharing::{Change, Node, Nodes, Site, Step};
use crate::program::{Expr, ExprKind, Role, StmtKind, VarId};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::Type;

impl Checker {
    /// Detaches a field taken into a Form A relink local (`at = self.head`), still checking aliases.
    pub fn take_relink_field(&mut self, var: VarId, value: &Expr, span: Span) {
        if let ExprKind::Field { of, name } = &value.kind {
            let written = self.place_written(of);
            self.change(of, Change::Itself, &written, span);
            let field_written = format!("{written}.{name}");
            self.change(value, Change::Itself, &field_written, span);
            self.detach_field(of, name);
        }

        let node = Node::made(Site::new(span, 0), value.ty.bare().clone());
        self.state.heap.begin(&node);
        self.state.heap.vars[var] = Nodes::from([node]);
    }

    /// Checks a verified in-place relinking `while` loop with separated current/rest/accumulator nodes.
    pub fn relink_while(
        &mut self,
        condition: &tree::Expr,
        body: &[tree::Stmt],
        span: Span,
        spec: &RelinkSpec,
    ) -> StmtKind {
        self.line = condition.span.start;
        let asked = self.condition(condition);
        let Some(place) = while_some_place(&asked).cloned() else {
            return StmtKind::While { condition: asked, body: Vec::new() };
        };

        if let ExprKind::Field { of, .. } = &place.kind {
            let owner = self.place_written(of);
            self.change(of, Change::Itself, &owner, span);
        }
        let place_name = self.place_written(&place);
        self.change(&place, Change::Itself, &place_name, span);

        let inner_ty = place.ty.bare().clone();
        let acc = self.vars.iter().position(|v| v.role == Role::Local && v.site == spec.acc_site);
        let checked = self.nested(|checker| {
            checker.assume(condition, true);
            checker.seed_relink_heap(&place, &inner_ty, &spec.field, acc, span);
            checker.block(body)
        });

        self.finish_relink_heap(&place, &inner_ty, acc, span);
        StmtKind::While { condition: asked, body: checked }
    }

    /// Seeds disjoint abstract nodes for the current node, its remainder, and the reversed prefix.
    fn seed_relink_heap(
        &mut self,
        place: &Expr,
        inner_ty: &Type,
        field: &str,
        acc: Option<VarId>,
        span: Span,
    ) {
        let cur = Node::made(Site::new(span, 0), inner_ty.clone());
        let acc_node = Node::made(Site::new(span, 1), inner_ty.clone());
        let rest = Node::made(Site::new(span, 2), inner_ty.clone());
        for node in [&cur, &acc_node, &rest] {
            self.state.heap.begin(node);
        }

        self.state.heap.put(&cur, &Step::Field(field.to_owned()), Nodes::from([rest]));
        self.set_place_nodes(place, Nodes::from([cur]));
        if let Some(acc) = acc {
            self.state.heap.vars[acc] = Nodes::from([acc_node]);
        }
    }

    /// Clears `place` (now `None`) and binds `acc` to a fresh owned chain node after the loop.
    fn finish_relink_heap(
        &mut self,
        place: &Expr,
        inner_ty: &Type,
        acc: Option<VarId>,
        span: Span,
    ) {
        self.set_place_nodes(place, Nodes::new());
        if let Some(pk) = canonical_place(place) {
            self.state
                .known
                .retain(|kp, _| !(kp.var == pk.var && kp.fields.starts_with(&pk.fields)));
        }

        if let Some(acc) = acc {
            let out = Node::made(Site::new(span, 3), inner_ty.clone());
            self.state.heap.begin(&out);
            self.state.heap.vars[acc] = Nodes::from([out]);
            self.vars[acc].changes = true;
            self.invalidate_var(acc);
        }
    }

    /// Replaces the abstract heap nodes stored at `place` (either a local or a direct field).
    fn set_place_nodes(&mut self, place: &Expr, nodes: Nodes) {
        match &place.kind {
            ExprKind::Local(var) => self.state.heap.vars[*var] = nodes,
            ExprKind::Field { of, name } => {
                let targets = self.detach_field(of, name);
                if nodes.is_empty() {
                    return;
                }

                let step = Step::Field(name.clone());
                for target in targets {
                    self.state.heap.put(&target, &step, nodes.clone());
                }
            }
            _ => {}
        }
    }

    /// Formats a steady variable or field chain as written in diagnostics (`self.head`, `head`).
    fn place_written(&self, place: &Expr) -> String {
        match &place.kind {
            ExprKind::Local(var) => self.vars[*var].name.clone(),
            ExprKind::Field { of, name } => format!("{}.{name}", self.place_written(of)),
            ExprKind::Known(inner) => self.place_written(inner),
            _ => "this".to_owned(),
        }
    }

    /// Clears `of.field` in the heap and separates a single self-recursive owner from its tail.
    fn detach_field(&mut self, of: &Expr, field: &str) -> Nodes {
        let targets = self.nodes(of);
        let step = Step::Field(field.to_owned());
        for target in &targets {
            self.state.heap.clear(target, &step);
        }
        if targets.len() == 1 {
            if let Some(only) = targets.first().filter(|n| n.is_one()) {
                self.state.heap.several.remove(only);
            }
        }
        targets
    }
}
