//! Conditions for discarding a calculation and repeating it in the original interpreter.

mod conversions;
mod reasons;

pub(super) use reasons::{closed, diagnostic};
use reasons::{Checked, SHARED};
use std::collections::{HashMap, HashSet};

use crate::program::{Each, Expr, ExprKind as E, Program, Source, Stmt, StmtKind as S, VarId};
use crate::source::Span;
use crate::types::builtins::Method;
use crate::types::Type;

/// Check every helper, not only the exported function. No helper can hand a borrowed object back.
pub(super) fn validate(program: &Program) -> Checked {
    for constant in &program.consts {
        Body::default().expr(&constant.value)?;
    }
    let mut calls = HashMap::new();
    for (function, _) in program.all_functions() {
        let mut check = Body::default();
        check.borrowed.extend(0..function.params.len());
        for default in function.params.iter().filter_map(|p| p.default.as_ref()) {
            check.expr(&default.value)?;
        }

        // The end of a loop can feed a borrowed value back into an earlier return.
        loop {
            let known = check.borrowed.len();
            check.locals.clear();
            check.stored.clear();
            check.block(&function.body)?;
            if known == check.borrowed.len() {
                break;
            }
        }
        calls.insert(function.name.as_str(), (function.span, check.calls));
    }

    // Strip leaves. What remains reaches a recursive call.
    while !calls.is_empty() {
        let leaf = calls
            .iter()
            .find(|(_, (_, edges))| edges.iter().all(|name| !calls.contains_key(name.as_str())));
        let Some((&key, _)) = leaf else {
            return Err((calls.values().next().unwrap().0, "recursive calls need Python"));
        };
        calls.remove(key);
    }
    Ok(())
}

/// Variables that can still denote an incoming object, and the collections currently being read.
#[derive(Default)]
struct Body {
    borrowed: HashSet<VarId>,
    walking: HashSet<VarId>,
    locals: HashMap<VarId, usize>,
    depth: usize,
    stored: HashSet<VarId>,
    calls: HashSet<String>,
}

impl Body {
    /// The result itself or its mutable contents can reach an argument or a module constant.
    fn borrowed(&self, value: &Expr) -> bool {
        if !value.ty.can_change() {
            return false;
        }
        match &value.kind {
            E::Const(_) => true,
            E::Local(id) => self.borrowed.contains(id),
            E::Arithmetic { .. } if matches!(value.ty, Type::Set(_)) => false,
            E::Call { .. } => false,
            E::Comprehension(one) => self.borrowed(&one.element),
            E::DictComprehension(one) => self.borrowed(&one.value),
            E::Choice { yes, no, .. } => self.borrowed(yes) || self.borrowed(no),

            E::Slice { .. }
            | E::Join { .. }
            | E::Sorted(_)
            | E::Method { method: Method::Copy, .. }
                if flat(&value.ty) =>
            {
                false
            }
            _ => value.children().into_iter().any(|one| self.borrowed(one)),
        }
    }

    /// A place must be local, and not an alias of the collection being iterated.
    fn write(&self, place: &Expr) -> Checked {
        if place.root().is_some_and(|id| self.borrowed.contains(&id) || self.walking.contains(&id))
        {
            return Err((
                place.span,
                "this change could affect an argument or the collection being iterated",
            ));
        }
        Ok(())
    }

    /// Check all exits, assignments and nested blocks with their enclosing iteration scopes.
    fn block(&mut self, lines: &[Stmt]) -> Checked {
        for line in lines {
            for value in line.values() {
                self.expr(value)?;
            }

            let before = self.walking.clone();
            match &line.kind {
                S::Set { var, value, .. } if value.ty.can_change() => {
                    if self.borrowed(value) {
                        self.borrowed.insert(*var);
                    }
                    self.locals.insert(*var, self.depth);
                }
                S::Unpack { slot, value } if value.ty.can_change() => {
                    self.borrowed.extend(slot.vars())
                }
                S::Return(Some(value)) if self.borrowed(value) => return Err((line.span, SHARED)),

                S::Put { place, value } => {
                    self.write(place)?;
                    if value.ty.can_change() {
                        self.store(value)?;
                    }
                }

                S::Update { place, .. } | S::Delete(place) | S::Swap { of: place, .. }
                    if !matches!(place.kind, E::Local(_)) || place.ty.can_change() =>
                {
                    self.write(place)?
                }
                S::For { each, .. } => self.each(each, line.span)?,
                S::Try(_) | S::Together(_) | S::Rust(_) => {
                    return Err((line.span, "this statement needs Python"))
                }
                _ => {}
            }

            for block in line.blocks() {
                let loop_level = usize::from(matches!(line.kind, S::For { .. } | S::While { .. }));
                self.depth += loop_level;
                self.block(block)?;
                self.depth -= loop_level;
            }
            self.walking = before;
        }
        Ok(())
    }

    /// Each mutable item must be independent, even across successive iterations.
    fn store(&mut self, value: &Expr) -> Checked {
        if self.borrowed(value) {
            return Err((value.span, SHARED));
        }
        // The place read by a slice is not the new list stored in the result.
        if matches!(value.kind, E::Slice { .. }) && flat(&value.ty) {
            return Ok(());
        }

        if let Some(var) = value.root() {
            if self.locals.get(&var) != Some(&self.depth) || !self.stored.insert(var) {
                return Err((value.span, "multiple results could share the same mutable object"));
            }
        }
        Ok(())
    }

    /// A loop item may be a reference into its source. Independent scalar items need no tracking.
    fn each(&mut self, each: &Each, span: Span) -> Checked {
        for level in each.levels() {
            if ordered(&level.source) {
                return Err((span, "the result could depend on set iteration order"));
            }
            self.borrowed.extend(&level.items);
            self.walking.extend(level.source.values().into_iter().filter_map(Expr::root));
        }
        Ok(())
    }

    /// Storing a mutable value in a literal also creates a potential alias in the result.
    fn storage(&mut self, value: &Expr) -> Checked {
        if let Some(place) = value.changed() {
            self.write(place)?;
        }

        match &value.kind {
            E::Compare { left, .. }
                if left.ty != Type::Float && left.ty.has(&|ty| *ty == Type::Float) =>
            {
                // Container equality shortcuts identical elements, even NaNs.
                return Err((value.span, "comparing containers of floats needs Python"));
            }

            E::Repeat { .. } if matches!(&value.ty, Type::List(t) if t.can_change()) => {
                return Err((value.span, "repetition would share mutable items"))
            }
            E::List(_) | E::Dict(_) | E::Tuple(_) => {
                for part in value.children().into_iter().filter(|arg| arg.ty.can_change()) {
                    self.store(part)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Inspect typed operations, including the sites in comprehension filters and sort keys.
    fn expr(&mut self, value: &Expr) -> Checked {
        self.storage(value)?;
        let before = self.walking.clone();
        if let E::Sorted(sort) = &value.kind {
            if sort.key.is_none() && from_set(&sort.list) {
                for expr in conversions::children(&sort.list)?.into_iter().chain(&sort.reverse) {
                    self.expr(expr)?;
                }
                return Ok(());
            }
        }

        match &value.kind {
            E::Comprehension(one) | E::SetComprehension(one) => self.each(&one.each, value.span)?,
            E::DictComprehension(one) => self.each(&one.each, value.span)?,
            E::Test(one) => self.each(&one.each, value.span)?,
            E::Call { function, .. } => {
                self.calls.insert(function.clone());
            }

            E::Method { method: Method::Pop, of, .. } if matches!(of.ty, Type::Set(_)) => {
                return Err((value.span, "the item chosen by set.pop depends on set order"))
            }
            E::Method { args, .. } if value.changed().is_some() => {
                for arg in args.iter().filter(|v| v.ty.can_change()) {
                    self.store(arg)?;
                }
            }

            E::Contains { of, item } if of.ty == Type::Bytes && item.ty != Type::Bytes => {
                return Err((value.span, "byte membership needs Python's range checks"))
            }
            E::Closure(_)
            | E::Rust(_)
            | E::CallValue { .. }
            | E::CallStatic(_)
            | E::CallMethod { .. } => {
                return Err((value.span, "this call or closure needs Python"))
            }
            _ => {}
        }

        for child in conversions::children(value)? {
            self.expr(child)?;
        }
        self.walking = before;
        Ok(())
    }
}

/// A full sort makes the original order of distinct set members immaterial.
fn from_set(list: &Expr) -> bool {
    let E::Comprehension(c) = &list.kind else { return false };
    matches!(c.each.source, Source::Set(_))
        && c.each.next.is_none()
        && c.each.conditions.is_empty()
        && matches!(c.element.kind, E::Local(_))
}

/// A copy of this collection cannot carry references to another mutable object.
fn flat(ty: &Type) -> bool {
    match ty {
        Type::List(item) | Type::Set(item) | Type::Dict(_, item) => !item.can_change(),
        _ => false,
    }
}

/// Set enumeration is observable even through wrappers such as `zip`.
fn ordered(source: &Source) -> bool {
    match source {
        Source::Set(_) => true,
        Source::Enumerate { of, .. } | Source::Reversed(of) => ordered(of),
        Source::Zip(all, _) => all.iter().any(ordered),
        Source::Applied(one) => ordered(&one.each.source),
        _ => false,
    }
}
