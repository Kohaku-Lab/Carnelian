//! A walk over one iterator as a `for` of Rust.

use crate::form::nicer::Nicer;
use crate::form::plain::flow::Frame;
use crate::form::plain::variables::How;
use crate::form::plain::Plain;
use crate::form::rust::{Expr, Stmt, StmtKind};
use crate::homes::Home;
use crate::program::{Exit, Iteration};
use crate::steps::{Does, Line, Make, Shape, Slot, Step, Way};
use crate::types::Type;

impl<'a> Plain<'a> {
    /// The walk as such a `for`, if releasing the iterator is all that closes it.
    pub(in crate::form::plain::flow) fn direct_walk(
        &mut self,
        body: &'a [Line],
        closes: &[Line],
        out: &mut Vec<Stmt>,
    ) -> bool {
        let [Line { step: Step::Loop { body, way }, .. }] = body else { return false };
        let [ask, open, rest @ ..] = body.as_slice() else { return false };
        let Some((walk, part, fails)) = single(&ask.step, &open.step, closes, *way) else {
            return false;
        };
        if !Nicer::chosen().loops || !self.begins.begins_with(part, How::First) {
            return false;
        }

        let Some(Stmt { kind: StmtKind::Let { name, value: Some(source), .. }, .. }) = out.last()
        else {
            return false;
        };
        let outer = self.frames.iter().any(|f| matches!(f, Frame::Closes(c) if !c.is_empty()));
        if self.names.of(walk) != name || (outer || fails) && !exhausts(rest, *way) {
            return false;
        }
        if fails && !self.propagates(walk) {
            return false;
        }

        let source = source.clone();
        out.pop();
        let (span, number) = (self.span, self.number);
        let (pattern, mut body) = self.loop_item(part, fails);
        self.frames.push(Frame::Way(*way));
        self.turns += 1;
        body.extend(self.lines(rest));
        self.turns -= 1;
        self.frames.pop();
        (self.span, self.number) = (span, number);

        let label = self.label(*way);
        let kind =
            StmtKind::For { label, pattern, source, is_slice: false, is_iterator: true, body };
        out.push(self.at_hand(kind));
        true
    }

    /// Whether `?` passes the error of an item on as the function declares it.
    fn propagates(&self, walk: Slot) -> bool {
        if !self.questions || self.frames.iter().any(|f| !matches!(f, Frame::Way(_))) {
            return false;
        }
        let Type::Iterator(one) = &self.body.slots[walk].ty else { return false };
        let Some(from) = &one.failure else { return false };

        if let ([error], Some(to)) = (one.raises.as_slice(), &self.raises.several) {
            // `?` only knows the errors that the function names.
            if !self.errors.cases(to).iter().any(|(case, _)| case == error) {
                return false;
            }
        }

        if one.raises.len() == 1 {
            return !from.contains("::")
                || matches!(from.as_str(), "std::io::Error" | "crn::ParseError");
        }

        let Some(to) = &self.raises.several else { return false };
        from == to || self.errors.conversion(from, to).is_some()
    }

    /// A local iterator error set that can leave through the caller's shared result.
    pub(super) fn walk_error(&self, line: &Line) -> Option<String> {
        let Step::Try { does, failed, error, .. } = &line.step else { return None };
        if !matches!(does, Does::Next { .. } | Does::Iterate(Iteration::Release))
            || !passes(failed, *error)
        {
            return None;
        }

        let from = self.raised(line, does)?;
        let to = self.raises.several.as_deref()?;
        self.errors.convertible(&from, to)?;
        Some(from)
    }

    /// The name behind `for`, and the lines that make the item of it.
    fn loop_item(&mut self, part: Slot, fails: bool) -> (String, Vec<Stmt>) {
        let view = matches!(self.homes.kinds[part], Home::View(_));
        if !fails && !view {
            return (self.names.of(part).to_owned(), vec![]);
        }

        let name = self.names.fresh("item");
        let mut value = Expr::name(&name);
        if fails {
            value = Expr::Try(Box::new(value));
        }
        if view {
            value = value.borrow();
        }
        let kind = self.fill(part, value);
        (name, vec![self.at_hand(kind)])
    }
}

/// Whether a loop asks one iterator, and releases just that one.
fn single(ask: &Step, open: &Step, closes: &[Line], way: usize) -> Option<(Slot, Slot, bool)> {
    let [close] = closes else { return None };
    let walk = ask.arg(0)?;
    if close.step.arg(0)? != walk {
        return None;
    }

    let (maybe, fails) = match (ask, &close.step) {
        (
            Step::Call { does: Does::Next { .. }, into: Some(s), .. },
            Step::Call { does: Does::Iterate(Iteration::Release), .. },
        ) => (*s, false),
        (
            Step::Try { does: Does::Next { .. }, into: Some(s), failed, error, .. },
            Step::Try { does: Does::Iterate(Iteration::Release), .. },
        ) if passes(failed, *error) => (*s, true),
        _ => return None,
    };

    let Step::Open { shape: Shape::Some, on, parts, no } = open else { return None };
    let [Some(part)] = parts.as_slice() else { return None };
    let [Line { step: Step::Leave { to: Way::Behind(exit), .. }, .. }] = no.as_slice() else {
        return None;
    };
    (*on == maybe && *exit == way).then_some((walk, *part, fails))
}

/// Whether these lines only pass the error to the caller.
fn passes(failed: &[Line], error: Slot) -> bool {
    matches!(failed, [Line { step: Step::Leave { to: Way::Failed(Exit::Caller), with: Some(s) }, .. }] if *s == error)
}

/// Whether nothing in the body leaves the loop.
fn exhausts(lines: &[Line], way: usize) -> bool {
    lines.iter().all(|line| match &line.step {
        Step::Leave { to, .. } => *to == Way::Again(way),
        Step::Make { what: Make::Closure { .. }, .. } => true,
        Step::Rust(_) | Step::Try { .. } | Step::Batch { .. } | Step::Together(_) => false,
        step => {
            step.cancelled().is_none() && step.below().into_iter().all(|block| exhausts(block, way))
        }
    })
}
