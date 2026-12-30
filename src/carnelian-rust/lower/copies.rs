//! Copies: where a value has to be made a second time, and the notes about it for `carnelian explain`.

use crate::form::rust::{Copy, Expr, Scan, Why};
use crate::lower::declarations::Lowerer;
use crate::lower::plan::Origin;
use crate::lower::stepped::is_shared;
use crate::lower::values::{Lowered, Rep};
use crate::program::{self, ExprKind, Mode, Role, VarId};
use crate::source::Span;
use crate::types::builtins::Method;
use crate::types::Type;

impl Lowerer<'_> {
    /// What `value` became, as something that can be kept.
    pub fn kept(&mut self, made: Lowered, value: &program::Expr) -> Expr {
        if made.is_copied(&value.ty) {
            self.note(value);
        }
        made.owned(&value.ty)
    }

    /// A value as it is now, since the lines that look at it change it.
    pub fn as_it_is(&mut self, value: &program::Expr) -> Expr {
        let made = self.value(value);
        if made.is_copied(&value.ty) {
            self.note_because(value, Why::Changes);
        }
        made.owned(&value.ty)
    }

    /// What was copied so far, in the order of the lines.
    pub fn copies_so_far(&mut self) -> Vec<Copy> {
        let mut copies = std::mem::take(&mut self.copies);
        copies.sort_by_key(|one| one.span.start);
        copies
    }

    /// Text indices that walk characters from the start, in the order of the lines.
    pub fn scans_so_far(&mut self) -> Vec<Scan> {
        let mut scans = std::mem::take(&mut self.scans);
        scans.sort_by_key(|one| one.span.start);
        scans
    }

    /// Notes that indexing a text counts characters from the start.
    pub fn note_scan(&mut self, value: &program::Expr) {
        let is_repeated = self.plan.told.is_repeated(value);
        let one = Scan { span: value.span, is_repeated };
        if !self.scans.contains(&one) {
            self.scans.push(one);
        }
    }

    /// `clone(value)`. The program asks for this copy, so it is only counted.
    pub fn asked_for(&mut self, value: &program::Expr) -> Expr {
        let before = self.copies.len();
        let made = self.owned(value);

        let is_it = |one: &Copy| one.span == value.span;
        if let Some(at) = self.copies[before..].iter().position(is_it) {
            self.copies.remove(before + at);
            self.clones += 1;
        }
        made
    }

    /// Notes that a value is copied.
    pub fn note(&mut self, value: &program::Expr) {
        // A text that stands in the program is written where it is needed, which is no copy of anything.
        if !matches!(value.kind, ExprKind::Text(_) | ExprKind::Bytes(_)) {
            let why = self.why(value);
            self.note_because(value, why);
        }
    }

    /// Notes that what a dict has for a key is copied. With another value for keys that are not there it is
    /// new in either case.
    pub fn note_found(&mut self, value: &program::Expr, count: usize) {
        if let ExprKind::Method { method: Method::Get, args, .. } = &value.kind {
            if args.len() == count && !value.ty.is_plain() {
                self.note(value);
            }
        }
    }

    /// Notes that a value is copied for this reason.
    pub fn note_because(&mut self, value: &program::Expr, why: Why) {
        // Another pointer to the same thing is no copy of it.
        let ty = value.ty.bare();
        let is_pointer =
            is_shared(ty) || self.is_handle(ty) || matches!(ty, Type::Function(_) | Type::Any(..));
        if program::by_steps() && is_pointer {
            return;
        }

        let is_repeated = self.plan.told.is_repeated(value);
        let one = Copy { span: value.span, ty: value.ty.clone(), why, is_repeated };
        if !self.copies.contains(&one) {
            self.copies.push(one);
        }
    }

    /// Notes that a name of a case gets a value of its own.
    pub fn note_variable(&mut self, var: VarId, why: Why) {
        let told = &self.plan.told;
        let Some(one) = told.vars.get(var) else {
            return;
        };
        let (span, is_repeated) = (told.named_at(var), told.is_of_a_loop(var));
        self.copies.push(Copy { span, ty: one.ty.clone(), why, is_repeated });
    }

    /// Why a value cannot be given away.
    fn why(&self, value: &program::Expr) -> Why {
        match &value.kind {
            ExprKind::Known(inner) | ExprKind::Handled { call: inner, .. } => self.why(inner),
            ExprKind::Local(var) => self.why_not(*var, value.span),

            ExprKind::Const(_) | ExprKind::ClassConst { .. } => Why::Constant,
            ExprKind::Method { method: Method::Get, of, .. } => Why::PartOf(self.written(of)),
            ExprKind::Method {
                method:
                    Method::Strip
                    | Method::Lstrip
                    | Method::Rstrip
                    | Method::RemovePrefix
                    | Method::RemoveSuffix,
                of,
                ..
            } => self.why_slice(of),

            // The first of several in some order is an item of the list as it was.
            _ => match value.lends() {
                Some((_, sources)) if sources.len() == 1 => Why::PartOf(self.written(sources[0])),
                _ => match value.part_of().map(|of| (of, &of.kind)) {
                    Some((_, ExprKind::Sorted(sort))) => Why::PartOf(self.written(&sort.list)),
                    Some((of, _)) => Why::PartOf(self.written(of)),
                    None => Why::Kept,
                },
            },
        }
    }

    /// Why a slice of `of` has to be copied to be kept.
    fn why_slice(&self, of: &program::Expr) -> Why {
        let kept = of.root().is_some()
            || matches!(of.kind, ExprKind::Const(_) | ExprKind::ClassConst { .. });
        Why::Slice(kept.then(|| self.written(of)))
    }

    /// Why a variable cannot be given away at a place where it is used.
    fn why_not(&self, var: VarId, here: Span) -> Why {
        let Some(one) = self.plan.told.vars.get(var) else {
            return Why::Kept;
        };
        let name = one.name.clone();

        // The next place, or another one in the same line.
        let line = |span: Span| {
            let (file, orig) = self.resolve_span(span);
            file.place(orig.start).line
        };
        let beside = || {
            let others = self.plan.told.others(var, here);
            others.into_iter().find(|span| line(*span) == line(here))
        };
        let next = self.plan.told.next(var, here).or_else(beside);
        let is_again = self.plan.told.is_needed_again(var, here);

        match one.role {
            Role::Item => Why::ItemOf(one.from.as_ref().map(|from| self.written(from))),
            Role::Param(Mode::Read) => {
                let is_last = next.is_none() && !is_again && !matches!(one.ty, Type::Maybe(_));
                Why::Lent(name, is_last.then(|| one.ty.clone()))
            }
            Role::Me(_) | Role::Param(Mode::Mutable) => Why::Lent(name, None),

            _ if matches!(self.reps[var], Rep::Ref | Rep::Slice | Rep::Inside) => {
                self.why_origin(var)
            }
            _ => match next {
                Some(next) => Why::NeededAt(name, next),
                None if is_again => Why::NeededAgain(name),
                None => Why::Kept,
            },
        }
    }

    /// Why a borrowed local cannot be given away, from the place it borrows from.
    fn why_origin(&self, var: VarId) -> Why {
        match self.plan.told.origin(var) {
            Some(Origin::Part(span)) => Why::PartOf(self.written_span(*span)),
            Some(Origin::Slice(span)) => Why::Slice(span.map(|one| self.written_span(one))),
            Some(Origin::Constant) => Why::Constant,
            None => Why::Kept,
        }
    }

    /// How the program writes a value.
    pub fn written(&self, value: &program::Expr) -> String {
        self.written_span(value.span)
    }

    /// How the program writes the text at `span`.
    pub fn written_span(&self, span: Span) -> String {
        let (file, span) = self.resolve_span(span);
        file.text[span.start..span.end].to_owned()
    }
}
