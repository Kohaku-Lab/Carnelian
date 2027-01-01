//! The release of a producer handle on every way out of a walk.

use super::Walk;
use crate::program::{Expr, ExprKind, Failing, Iteration, Source};
use crate::steps::writer::Writer;
use crate::steps::{Does, Line, Slot, Step};
use crate::types::Type;

/// A cursor that must drop its remaining items or release its loans at the loop's exit.
pub(super) fn scoped_iterator(source: &Source) -> bool {
    if let Source::List(of) = source {
        return matches!(of.kind, ExprKind::Give(_));
    }
    let Source::Rust { of, .. } = source else { return false };
    let mut value = of;
    while let ExprKind::Handled { call, .. } | ExprKind::Hold { body: call, .. } = &value.kind {
        value = call;
    }
    matches!(&value.kind, ExprKind::Rust(call) if !call.borrows.is_empty())
        && value.ty.foreign().is_some_and(|ty| ty.borrows)
}

impl Writer {
    /// Holds one operand and protects it while evaluating the remaining operands.
    pub fn acquired(
        &mut self,
        var: Slot,
        value: &Expr,
        body: &Expr,
        release: Option<&Failing>,
    ) -> Slot {
        self.value_into(var, value);
        if matches!(value.ty, Type::Iterator(_)) {
            self.slots[var].kind = crate::steps::Kind::Prepared;
        }
        let Some(fails) = release else { return self.value(body) };
        let at = self.lines.len();
        let result = self.value(body);
        let mut lines = self.lines.split_off(at);
        self.protect(&mut lines, var, fails);
        self.lines.extend(lines);
        result
    }

    /// On an acquisition failure the innermost release runs first, before the outer error handler.
    fn protect(&mut self, lines: &mut [Line], var: Slot, fails: &Failing) {
        for line in lines {
            match &mut line.step {
                Step::Make { what: crate::steps::Make::Closure { .. }, .. } => {}
                Step::Try { failed, .. } => {
                    let closes = self.block(|writer| {
                        let does = Does::Iterate(Iteration::Release);
                        let args = vec![var];

                        if fails.errors.is_empty() {
                            writer.push(Step::Call { into: None, does, args });
                        } else {
                            writer.tries(None, (does, args), &fails.errors, &fails.how, fails.exit);
                        }
                    });

                    let body = std::mem::take(failed);
                    let step = Step::Scope { way: self.way(), body, closes };
                    failed.push(Line { number: 0, step, span: line.span });
                }
                step => {
                    for block in step.below_mut() {
                        self.protect(block, var, fails);
                    }
                }
            }
        }
    }

    /// A release for each iterator that a walk asks, from left to right.
    pub(super) fn releases(&mut self, walk: &Walk<'_>) -> Vec<(Slot, Vec<Line>)> {
        match walk {
            Walk::Next { walk, .. }
                if self.slots[*walk].ty.foreign().is_some_and(|one| one.holds_callback()) =>
            {
                let step = Step::Call { into: None, does: Does::HandsOver, args: vec![*walk] };
                let closes = self.block(|writer| writer.push(step));
                vec![(*walk, closes)]
            }
            Walk::Next { walk, fails, .. } => {
                let Type::Iterator(sig) = &self.slots[*walk].ty else { return Vec::new() };
                let raises = sig.raises.clone();
                let does = Does::Iterate(Iteration::Release);
                let args = vec![*walk];

                let closes = self.block(|writer| match fails {
                    Some(f) => writer.tries(None, (does, args), &raises, &f.how, f.exit),
                    None => writer.push(Step::Call { into: None, does, args }),
                });
                vec![(*walk, closes)]
            }

            Walk::Numbered { of, .. } | Walk::Applied { of, .. } => self.releases(of),
            Walk::Beside(parts, _) => parts.iter().flat_map(|part| self.releases(part)).collect(),
            _ => Vec::new(),
        }
    }

    /// Puts a scope around a walk for each of its iterators.
    pub(super) fn walk_scope(
        &mut self,
        source: &Source,
        step: Step,
        cleanup: Vec<(Slot, Vec<Line>)>,
    ) {
        if !cleanup.is_empty()
            && source.values().iter().any(|e| {
                e.root().is_some_and(|v| self.slots[v].kind == crate::steps::Kind::Prepared)
            })
        {
            self.push(Step::Begin);
        }
        self.push(step);

        for (slot, closes) in cleanup.into_iter().rev() {
            // A later source can fail while being evaluated, before the loop begins.
            let acquired = self
                .lines
                .iter()
                .rposition(|line| matches!(line.step, Step::Name { into, .. } if into == slot));
            let start = match acquired {
                Some(at) => at + 1,
                None if self.slots[slot].ty.foreign().is_some() => self.lines.len() - 1,
                None => continue,
            };
            let body = self.lines.split_off(start);
            let way = self.way();
            self.push(Step::Scope { way, body, closes });
        }
    }
}
