//! Functions as values, with their own parameters and lines.

use crate::form::plain::flow::Raises;
use crate::form::plain::Plain;
use crate::form::questions::{asking, Known};
use crate::form::rust::{Expr, Stmt, StmtKind};
use crate::homes::{Home, Layer};
use crate::layout;
use crate::steps::{ends, Kind, Line, Make, Slot, Step};
use crate::types::{Signature, Type};

impl<'a> Plain<'a> {
    /// A function that looks at the slots around it, or keeps what it needs of them for good.
    pub fn closure(
        &mut self,
        line: &Line,
        into: Slot,
        params: &[Slot],
        lines: &'a [Line],
    ) -> StmtKind {
        let kept = &self.body.slots[into];
        if let Type::Iterator(item) = &kept.ty {
            return self.generator(line, into, item, lines);
        }
        let Type::Function(signature) = &kept.ty else {
            return StmtKind::Value(self.no_rust("a closure without a signature"));
        };

        // Only a crate that calls it right here takes one that keeps nothing.
        let is_retained = kept.kind == Kind::Retained;
        let is_lent = kept.is_own && !is_retained;
        let (outside, mut inside) = if is_lent { Default::default() } else { self.captures(line) };

        let params = self.closure_params(params, signature, is_lent, &mut inside);
        inside.extend(self.closure_body(line, signature, lines));
        let gives = self.result_of(signature, kept.is_own);
        let function = Expr::Function { params, gives, body: inside };
        if is_lent {
            return self.fill(into, function);
        }

        let sent = self.jobs.threaded.contains(&into);
        let ty = sent.then(|| layout::thread_callback(signature));
        let stored = Expr::Stored { function: Box::new(function), ty };
        let made =
            if is_retained || sent { stored } else { Expr::call("std::rc::Rc::new", stored) };
        let made = if outside.is_empty() { made } else { Expr::block(outside, made) };
        self.fill(into, made)
    }

    /// Concrete Rust parameters for a closure and any local copies of plain values.
    fn closure_params(
        &mut self,
        params: &[Slot],
        signature: &Signature,
        is_lent: bool,
        inside: &mut Vec<Stmt>,
    ) -> Vec<String> {
        let params = params.iter().zip(&signature.takes).map(|(&slot, taken)| {
            let name = self.names.of(slot).to_owned();

            if is_lent && self.body.slots[slot].is_view && matches!(taken.ty, Type::Rust(_)) {
                let ty = layout::rust(&taken.ty, self.homes.kinds[slot]);
                return format!("{name}: {ty}");
            }

            if taken.is_open && self.homes.kinds[slot] == Home::Value {
                let value = Some(self.name(slot).deref());
                let kind = StmtKind::Let {
                    mutable: self.changing[slot],
                    name: name.clone(),
                    ty: None,
                    value,
                };
                inside.push(self.at_hand(kind));

                return format!("{name}: {}", layout::argument(taken));
            }

            let word = if self.changing[slot] { "mut " } else { "" };
            format!("{word}{name}: {}", layout::argument(taken))
        });
        params.collect()
    }

    /// A generator expression holds its inputs directly in a single progress handle.
    fn generator(
        &mut self,
        line: &Line,
        into: Slot,
        item: &Signature,
        lines: &'a [Line],
    ) -> StmtKind {
        let (setup, mut inside) = self.captures(line);
        let output = self.names.fresh("out");
        let outer = self.output.replace(output.clone());
        inside.extend(self.own_lines(item, lines));
        self.output = outer;
        let start = if prepared(lines) { "prepared" } else { "new" };
        let value = self.progress(line, start, &output, inside);
        self.fill(into, Expr::block(setup, value))
    }

    /// The lines of a closure. One with a `yield` makes an iterator.
    fn closure_body(&mut self, line: &Line, sig: &Signature, lines: &'a [Line]) -> Vec<Stmt> {
        let outer = self.output.take();
        let Step::Make { what: Make::Closure { yields, captures, params, .. }, .. } = &line.step
        else {
            unreachable!()
        };
        let iter = match &sig.gives {
            Type::Iterator(item) if *yields => Some(item.as_ref()),
            _ => None,
        };

        self.output = iter.map(|_| self.names.fresh(if suspends(lines) { "out" } else { "_out" }));
        let mut body = self.own_lines(iter.unwrap_or(sig), lines);
        let output = std::mem::replace(&mut self.output, outer);
        let Some(output) = output else { return body };

        let mut setup = Vec::new();
        for &slot in captures.iter().chain(params) {
            let value = self.name(slot);
            if self.body.slots[slot].ty.is_plain() {
                continue;
            }

            setup.push(self.names_again(slot, value.method("to_owned", Vec::new())));
            if matches!(self.homes.kinds[slot], Home::View(_)) {
                body.insert(0, self.names_again(slot, self.name(slot).borrow()));
            }
        }

        let code = self.progress(line, "new", &output, body);
        setup.push(self.at_hand(StmtKind::Return(Some(code))));
        setup
    }

    /// The shared progress value for a producer or a generator expression.
    fn progress(&mut self, line: &Line, start: &str, output: &str, mut body: Vec<Stmt>) -> Expr {
        let site = self.places.site(line.span);
        let head =
            format!("carnelian_std::Iterating::{start}({site:?}, move |{output}| async move {{");

        let result = match body.last().map(|line| &line.kind) {
            Some(StmtKind::Return(Some(_))) => {
                let Some(Stmt { kind: StmtKind::Return(Some(value)), .. }) = body.pop() else {
                    unreachable!()
                };
                value
            }
            _ => Expr::Unit,
        };

        let block = Expr::block(body, result);
        Expr::Written(vec![Ok(head), Err(block), Ok("})".into())])
    }

    /// The lines of a closure. What leaves in them leaves only the closure.
    fn own_lines(&mut self, signature: &Signature, lines: &'a [Line]) -> Vec<Stmt> {
        let span = self.span;
        let frames = std::mem::take(&mut self.frames);
        let raises = Raises::closure(signature);
        let raises = std::mem::replace(&mut self.raises, raises);

        let outer = std::mem::take(&mut self.jobs.cooperative);
        let mut all = self.lines(lines);
        self.jobs.cooperative = outer;
        if !ends(lines) && (self.output.is_some() || self.raises.is_any()) {
            let kind = StmtKind::Return(Some(Expr::call("Ok", Expr::Unit)));
            all.push(self.at_hand(kind));
        }

        if self.questions && self.raises.is_any() {
            let known = Known { cases: self.cases().into_iter().collect(), ..Default::default() };
            asking(&mut all, &known);
        }

        self.raises = raises;
        self.frames = frames;
        self.span = span;
        all
    }

    /// The type of what a closure gives, if it gives something.
    fn result_of(&self, signature: &Signature, native: bool) -> Option<String> {
        if native && signature.gives.work_output().is_some() {
            return None;
        }
        let gives = if native && matches!(signature.gives, Type::Rust(_)) {
            layout::rust(&signature.gives, Home::Own)
        } else {
            layout::stored(&signature.gives)
        };
        match &signature.failure {
            Some(error) => Some(format!("Result<{gives}, {}>", layout::type_name(error))),
            None => (signature.gives != Type::None).then_some(gives),
        }
    }

    /// The lines before a closure that give it what it keeps, and those in it that let each of these be
    /// what it is outside.
    fn captures(&mut self, line: &Line) -> (Vec<Stmt>, Vec<Stmt>) {
        let (mut outside, mut inside) = (Vec::new(), Vec::new());
        let slots: Vec<Slot> = self.homes.held[line.number].iter().map(|(slot, _)| *slot).collect();

        for (at, slot) in slots.into_iter().enumerate() {
            let value = self.given(line, at);
            // A moved owner already has its final name and mutability in the worker.
            if self.body.slots[slot].is_own
                && (self.body.slots[slot].ty.is_container()
                    || matches!(self.body.slots[slot].ty, Type::Class(..)))
                && matches!(&value, Expr::Name(name) if *name == self.names.of(slot))
            {
                continue;
            }
            outside.push(self.names_again(slot, value));

            let itself = self.name(slot);
            let value = match (self.homes.kinds[slot], &self.body.slots[slot].ty) {
                (Home::View(Layer::Data), Type::Str) => itself.method("as_str", vec![]),
                (Home::View(Layer::Data), Type::Bytes) => itself.method("as_slice", vec![]),
                (Home::View(_), _) => itself.borrow(),
                _ => continue,
            };
            inside.push(self.names_again(slot, value));
        }
        (outside, inside)
    }

    /// `let x = value`, for a name that stands for the same thing already.
    fn names_again(&self, slot: Slot, value: Expr) -> Stmt {
        let name = self.names.of(slot).to_owned();
        self.at_hand(StmtKind::Let { mutable: false, name, ty: None, value: Some(value) })
    }
}

/// Whether the outer walk can release a source on its first poll.
fn prepared(lines: &[Line]) -> bool {
    lines.iter().any(|line| match &line.step {
        Step::Begin => true,
        Step::Make { what: Make::Closure { .. }, .. } => false,
        step => step.below().into_iter().any(prepared),
    })
}

/// Whether this body itself gives an item, excluding local functions.
pub(in crate::form::plain) fn suspends(lines: &[Line]) -> bool {
    lines.iter().any(|line| match &line.step {
        Step::Suspend(_) => true,
        Step::Make { what: Make::Closure { .. }, .. } => false,
        step => step.below().into_iter().any(suspends),
    })
}
