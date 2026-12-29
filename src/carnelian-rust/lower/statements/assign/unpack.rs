//! Tuple bindings and exact-length slice patterns, checked before assigning to existing places.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Helper, StmtKind};
use crate::lower::named::needs_size;
use crate::lower::statements::in_tuple;
use crate::lower::types::owned;
use crate::lower::values::Rep;
use crate::program::{self, Slot};
use crate::source::Span;

impl Lowerer<'_> {
    /// Evaluate the source once and bind its components from the outside in.
    pub fn unpacked(&mut self, slot: &Slot, value: &program::Expr) -> Vec<StmtKind> {
        let mut lines = Vec::new();
        if let Slot::List(slots, span) = slot {
            let expr = self.unpack_source(value, &mut lines);

            let name = match expr {
                Expr::Name(name) => name,
                expr => {
                    let name = self.plan.fresh("items");
                    let ty = needs_size(value).then(|| owned(&value.ty));

                    lines.push(StmtKind::Let {
                        mutable: false,
                        name: name.clone(),
                        ty,
                        value: Some(expr),
                    });
                    name
                }
            };

            let copy = value.vars().iter().any(|v| self.plan.changes(*v));
            self.list_slots(&name, slots, *span, copy, &mut lines);
        } else {
            let ty = needs_size(value).then(|| owned(&value.ty));
            let value = Some(self.owned(value));
            let name = self.slot_pattern(slot, false, false, &mut lines);
            lines.insert(0, StmtKind::Let { mutable: false, name, ty, value });
        }
        lines
    }

    /// Give a temporary list a lifetime long enough for the slice pattern to borrow it.
    fn unpack_source(&mut self, value: &program::Expr, lines: &mut Vec<StmtKind>) -> Expr {
        if let program::ExprKind::Slice { of, from, to, step: None } = &value.kind {
            if of.root().is_none() {
                let name = self.plan.fresh("source");
                let value = Some(self.unpack_source(of, lines));
                lines.push(StmtKind::Let { mutable: false, name: name.clone(), ty: None, value });
                let (from, to) = self.ends(from.as_deref(), to.as_deref());
                return self.help(Helper::Slice, vec![Expr::Name(name).borrow(), from, to]);
            }
        }

        let made = self.value(value);
        match made.rep {
            Rep::Place if !matches!(made.expr, Expr::Name(_)) => made.expr.borrow(),
            Rep::Ref | Rep::Slice if value.root().is_none() => made.owned(&value.ty),
            _ => made.expr,
        }
    }

    /// The length check shared by assignments, loops and comprehensions.
    pub fn list_pattern(
        &self,
        list: &str,
        parts: Vec<String>,
        mutable: bool,
        span: Span,
    ) -> StmtKind {
        StmtKind::LetList { parts, list: list.to_owned(), mutable, location: self.stop_at(span) }
    }

    /// A nested pattern checks its own length after the enclosing list has matched.
    fn list_slots(
        &mut self,
        list: &str,
        slots: &[Slot],
        span: Span,
        copy: bool,
        lines: &mut Vec<StmtKind>,
    ) {
        let at = lines.len();
        let parts = slots.iter().map(|slot| self.slot_pattern(slot, true, copy, lines)).collect();
        lines.insert(at, self.list_pattern(list, parts, false, span));
    }

    /// Bind tuples by value, and keep a reference into a list until a change needs an owned part.
    fn slot_pattern(
        &mut self,
        slot: &Slot,
        borrowed: bool,
        copy: bool,
        lines: &mut Vec<StmtKind>,
    ) -> String {
        let var = match slot {
            Slot::Several(slots) => {
                let parts = slots.iter().map(|slot| self.slot_pattern(slot, borrowed, copy, lines));
                return in_tuple(parts.collect());
            }

            Slot::List(slots, span) => {
                let name = self.plan.fresh("items");
                self.list_slots(&name, slots, *span, copy, lines);
                return name;
            }
            Slot::One(var) => *var,
        };

        if !self.plan.is_used(var) {
            return "_".to_owned();
        }
        let mutable = self.plan.changes(var);
        let name = self.plan.rust(var);
        if !borrowed {
            return if mutable { format!("mut {name}") } else { name };
        }

        if mutable || copy {
            let part = Expr::name(&name);
            let value = if self.types[var].is_plain() {
                part.deref()
            } else {
                part.method("clone", vec![])
            };

            lines.push(StmtKind::Let { mutable, name: name.clone(), ty: None, value: Some(value) });
        } else if self.types[var].is_plain() {
            self.derefs.insert(var);
        } else {
            self.reps[var] = Rep::Ref;
        }
        name
    }
}
