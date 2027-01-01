//! Operations that evaluate an initial value after the source and before its first item.

use crate::program::{Expr, ExprKind, Op};
use crate::steps::writer::Writer;
use crate::steps::{Does, Link, Make, Place, Slot, Step};
use crate::types::Type;

impl Writer {
    /// A single value is assigned to every key, even when it is a mutable object.
    pub fn filled_dict(&mut self, input: &Expr, initial: &Expr, result: &Type) -> Slot {
        let ExprKind::Comprehension(made) = &input.kind else {
            return self.misses("the keys of a dictionary");
        };
        let walk = self.start(&made.each.source);
        let value = self.value(initial);
        let from = self.still(value);
        let into = self.make(Make::Dict(Vec::new()), result.clone());

        self.go_through(&made.each, walk, &mut |writer, _| {
            let key = writer.value(&made.element);
            let place = Place { root: into, path: vec![Link::Key(key)] };
            writer.push(Step::Put { place, from });
        });
        into
    }

    /// A running total, including a compensation term for floating-point additions.
    pub fn sum_from(&mut self, input: &Expr, start: &Expr, result: &Type) -> Slot {
        let ExprKind::Comprehension(made) = &input.kind else {
            return self.misses("the items of a sum");
        };
        let walk = self.start(&made.each.source);
        let first = self.value(start);
        let float = *result == Type::Float;
        let state = if float { Type::Tuple(vec![Type::Float; 2]) } else { result.clone() };
        let total = self.changing(state.clone());

        if float {
            let zero = self.make(Make::Float(0.0), Type::Float);
            let pair = self.make(Make::Tuple(vec![first, zero]), state.clone());
            self.name(total, pair);
        } else {
            self.name(total, first);
        }

        self.go_through(&made.each, walk, &mut |writer, _| {
            let item = writer.value(&made.element);
            let step = if float { Does::AddFloat } else { Does::Compute(Op::Add) };
            let next = writer.call(step, vec![total, item], state.clone());
            writer.put(total, next);
        });
        if float {
            self.call(Does::TotalFloat, vec![total], Type::Float)
        } else {
            total
        }
    }
}
