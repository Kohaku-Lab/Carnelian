//! Repeated slices of a fixed text, and a list slice read only by a second slice.

use std::collections::{BTreeMap, HashSet};

use crate::form::plain::Plain;
use crate::form::questions::Known;
use crate::form::rust::{Expr, Helper, Stmt, StmtKind};
use crate::homes::Home;
use crate::steps::{Kind, Line, Step};
use crate::types::Type;

/// A text has to have its final name and value before the loop starts.
pub fn slices(lines: &mut Vec<Stmt>, known: &Known, plain: &mut Plain) {
    if !plain.helpers.contains(&Helper::TextSlice) && !plain.helpers.contains(&Helper::Slice) {
        return;
    }
    if has_rust(&plain.body.lines) {
        return;
    }

    let mut scope = Scope::default();
    let mut texts = HashSet::new();
    let mut lists = HashSet::new();
    for (slot, kept) in plain.body.slots.iter().enumerate() {
        let name = plain.names.of(slot);

        if let Type::List(item) = &kept.ty {
            if item.is_plain() || matches!(**item, Type::BigInt | Type::Str | Type::Bytes) {
                lists.insert(name.to_owned());
            }
        }

        if kept.kind == Kind::Value
            && kept.ty == Type::Str
            && known.fixed.contains(name)
            && matches!(plain.homes.kinds[slot], Home::View(_))
            && !kept.lambda
        {
            texts.insert(name.to_owned());
            if kept.given.is_some() {
                scope.ready.insert(name.to_owned());
            }
        }
    }

    let mut pass = Slices { texts, lists, plain };
    pass.block(lines, scope);
}

/// Raw Rust may change a binding without going through a step that says so.
fn has_rust(lines: &[Line]) -> bool {
    lines.iter().any(|line| {
        matches!(line.step, Step::Rust(_)) || line.step.below().into_iter().any(has_rust)
    })
}

/// A stable text can keep its position table for other slices in the same block.
#[derive(Clone, Default)]
struct Scope {
    ready: HashSet<String>,
    tables: BTreeMap<String, String>,
}

/// Values that a loop can slice without keeping a new copy.
struct Slices<'a, 'b> {
    texts: HashSet<String>,
    lists: HashSet<String>,
    plain: &'a mut Plain<'b>,
}

impl Slices<'_, '_> {
    /// A table is local to the block where the loop runs, never to a closure.
    fn block(&mut self, lines: &mut Vec<Stmt>, mut scope: Scope) {
        for mut line in std::mem::take(lines) {
            let kind = &mut line.kind;

            if matches!(kind, StmtKind::For { .. } | StmtKind::While { .. }) {
                let mut needed = Vec::new();
                for child in kind.blocks_mut() {
                    repeated(child, &scope, &mut needed);
                }
                for text in needed {
                    self.table(&mut scope, lines, text, line.span);
                }
            }

            for expr in kind.values_mut() {
                self.value(expr, &scope);
            }
            if let StmtKind::Let { name, value: Some(_), mutable: false, .. } = kind {
                if self.texts.contains(name) {
                    scope.ready.insert(name.clone());
                }
            }

            let item = match kind {
                StmtKind::For { pattern, .. } if self.texts.contains(pattern) => {
                    Some(pattern.clone())
                }
                _ => None,
            };

            for child in kind.blocks_mut() {
                let mut inside = scope.clone();
                inside.ready.extend(item.clone());
                self.block(child, inside);
            }
            lines.push(line);
        }
    }

    /// One test for ASCII, plus a table built only if the loop slices non-ASCII text.
    fn table(
        &mut self,
        scope: &mut Scope,
        lines: &mut Vec<Stmt>,
        text: String,
        span: crate::source::Span,
    ) {
        let name = self.plain.names.fresh("slices");
        let value = Some(Expr::call("crn::TextSlices::new", Expr::name(&text)));
        let kind = StmtKind::Let { name: name.clone(), mutable: false, ty: None, value };
        scope.tables.insert(text, name);
        lines.push(Stmt { kind, span });
        self.plain.helpers.insert(Helper::TextSlices);
        self.plain.told.indexed.push(span);
    }

    /// Keep the bounds in place, including any failures in their evaluation.
    fn value(&self, expr: &mut Expr, scope: &Scope) {
        if matches!(expr, Expr::Function { .. } | Expr::Closure { .. }) {
            return;
        }
        for part in expr.all_parts_mut() {
            self.value(part, scope);
        }

        let Expr::Help { helper, args } = expr else { return };
        match helper {
            Helper::TextSlice => {
                let Expr::Name(text) = &args[0] else { return };
                if let Some(name) = scope.tables.get(text) {
                    *expr = Expr::name(name).method("slice", args.split_off(1));
                }
            }
            Helper::Slice | Helper::SliceStep => lend(args, &self.lists),
            _ => {}
        }
    }
}

/// Sources already bound outside this loop, ordered by first use.
fn repeated(lines: &mut [Stmt], scope: &Scope, needed: &mut Vec<String>) {
    for line in lines {
        for expr in line.kind.values_mut() {
            sources(expr, scope, needed);
        }
        for child in line.kind.blocks_mut() {
            repeated(child, scope, needed);
        }
    }
}

/// A direct name only: field reads and lookups might give a different text next time.
fn sources(expr: &mut Expr, scope: &Scope, needed: &mut Vec<String>) {
    if matches!(expr, Expr::Function { .. } | Expr::Closure { .. }) {
        return;
    }

    if let Expr::Help { helper: Helper::TextSlice, args } = expr {
        if let Expr::Name(name) = &args[0] {
            if scope.ready.contains(name)
                && !scope.tables.contains_key(name)
                && !needed.contains(name)
            {
                needed.push(name.clone());
            }
        }
    }

    for part in expr.all_parts_mut() {
        sources(part, scope, needed);
    }
}

/// A nested read can borrow the first slice if no bound can write to the list.
fn lend(args: &mut [Expr], lists: &HashSet<String>) {
    let Some((Expr::Borrow(first), ends)) = args.split_first_mut() else { return };
    let Expr::Method { on, name, .. } = &mut **first else { return };
    if name != "to_vec" || !ends.iter().all(bound) {
        return;
    }
    let Expr::Help { helper: Helper::Slice, args: inner } = &**on else { return };
    let Expr::Borrow(list) = &inner[0] else { return };
    let Expr::Name(list) = &**list else { return };
    if lists.contains(list) {
        args[0] = std::mem::replace(&mut **on, Expr::Unit);
    }
}

/// No user code, even on the path from a large integer to a slice bound.
fn bound(value: &Expr) -> bool {
    match value {
        Expr::Int(_) | Expr::Name(_) | Expr::Line(_) => true,
        Expr::Borrow(one) | Expr::Negate(one) => bound(one),
        Expr::Call { function, args } => {
            matches!(function.as_str(), "Some" | "carnelian_std::bigint::bound")
                && args.iter().all(bound)
        }

        Expr::Written(parts) => matches!(parts.as_slice(), [Ok(start), Err(x), Ok(close)]
            if start == "carnelian_std::bigint::BigInt::from(" && close == ")" && bound(x)),
        _ => false,
    }
}
