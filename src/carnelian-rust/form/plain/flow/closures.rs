//! Functions as values, with their own parameters and lines.

use crate::form::plain::flow::Raises;
use crate::form::plain::Plain;
use crate::form::rust::{Expr, Stmt, StmtKind};
use crate::homes::{Home, Layer};
use crate::layout;
use crate::steps::{ends, Kind, Line, Slot};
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
        let body: &'a crate::steps::Body = self.body;
        let kept = &body.slots[into];
        let Type::Function(signature) = &kept.ty else {
            return StmtKind::Value(self.no_rust("a closure without a signature"));
        };

        // Only a crate that calls it right here takes one that keeps nothing.
        let is_retained = kept.kind == Kind::Retained;
        let is_lent = kept.is_own && !is_retained;
        let (outside, mut inside) = if is_lent { Default::default() } else { self.captures(line) };

        let params = params.iter().zip(&signature.takes).map(|(&slot, taken)| {
            let name = self.names.of(slot).to_owned();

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
        let params = params.collect();

        inside.extend(self.own_lines(signature, lines));
        let function = Expr::Function { params, gives: self.result_of(signature), body: inside };
        if is_lent {
            return self.fill(into, function);
        }

        let sent = self.jobs.threaded.contains(&into);
        let ty = sent.then(|| layout::thread_callback(signature));
        let stored = Expr::Stored { function: Box::new(function), ty };
        let made =
            if is_retained || sent { stored } else { Expr::call("std::rc::Rc::new", stored) };
        let made = match outside.is_empty() {
            true => made,
            false => Expr::block(outside, made),
        };
        self.fill(into, made)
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
        if !ends(lines) && self.raises.is_any() {
            let kind = StmtKind::Return(Some(Expr::call("Ok", Expr::Unit)));
            all.push(self.at_hand(kind));
        }

        if self.questions && self.raises.is_any() {
            let known = crate::form::questions::Known {
                cases: self.cases().into_iter().collect(),
                ..Default::default()
            };
            crate::form::questions::asking(&mut all, &known);
        }

        self.raises = raises;
        self.frames = frames;
        self.span = span;
        all
    }

    /// The type of what a closure gives, if it gives something.
    fn result_of(&self, signature: &Signature) -> Option<String> {
        let gives = layout::stored(&signature.gives);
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
