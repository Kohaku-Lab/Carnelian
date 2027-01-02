//! `match`: each arm is a scope that is left where its case is not for the value.

use crate::program::{Arm, Case, Comparison, Expr, Op};
use crate::steps::writer::Writer;
use crate::steps::{Does, Link, Make, Shape, Slot, Step, Way};
use crate::types::Type;

impl Writer {
    /// The first arm whose case is for the subject. There always is one.
    pub fn matches(&mut self, subject: &Expr, arms: &[Arm]) {
        let on = self.value(subject);

        // The only case is for every value, and there is no other one to go on to.
        if let [Arm { case, guard: None, body, .. }] = arms {
            self.case(case, on, Way::Never);
            return self.lines(body);
        }

        self.first_of(arms, Way::Never, |writer, arm, other| {
            writer.case(&arm.case, on, other);
            if let Some(guard) = &arm.guard {
                let holds = writer.value(guard);
                writer.unless(holds, other);
            }
            writer.lines(&arm.body);
        });
    }

    /// Tries one after the other, where each says how to go on to the next, and goes `none` behind the last.
    fn first_of<T>(&mut self, all: &[T], none: Way, tries: impl Fn(&mut Writer, &T, Way)) {
        let end = self.way();

        let body = self.block(|writer| {
            for one in all {
                let way = writer.way();
                let body = writer.block(|writer| {
                    tries(writer, one, Way::Behind(way));
                    writer.leave(Way::Behind(end), None);
                });
                writer.push(Step::Scope { way, body, closes: Vec::new() });
            }

            writer.leave(none, None);
        });
        self.push(Step::Scope { way: end, body, closes: Vec::new() });
    }

    /// Goes `other` when the value in `on` is not made like this, and gives names to its parts.
    fn case(&mut self, case: &Case, on: Slot, other: Way) {
        match case {
            Case::Any => {}
            Case::Invalid => self.leave(other, None),
            Case::Compared { value, .. } => self.same_value(value, on, other),
            Case::Name(var) => self.name(*var, on),
            Case::As(inner, var) => {
                self.case(inner, on, other);
                self.name(*var, on);
            }

            Case::Int(number) => self.is_like(Make::Int(*number), Type::Int, on, other),
            Case::Float(number) => self.is_like(Make::Float(*number), Type::Float, on, other),
            Case::Bool(value) => self.is_like(Make::Bool(*value), Type::Bool, on, other),
            Case::Text(text) => self.is_like(Make::Text(text.clone()), Type::Str, on, other),
            Case::Bytes(all) => self.is_like(Make::Bytes(all.clone()), Type::Bytes, on, other),

            Case::Nothing => {
                let is_it = self.call(Does::IsNone { is_not: false }, vec![on], Type::Bool);
                self.unless(is_it, other);
            }

            Case::Some(inner) => {
                let Type::Maybe(ty) = self.slots[on].ty.clone() else {
                    // It was known before not to be `None`.
                    return self.case(inner, on, other);
                };
                let known = self.slot(*ty);
                self.opens(on, Shape::Some, vec![Some(known)], other);
                self.case(inner, known, other);
            }

            Case::Tuple(parts) => match self.slots[on].ty.clone() {
                Type::Tuple(types) => self.parts(parts, &types, on, other),
                _ => {
                    self.misses("the parts of this case");
                }
            },
            Case::Wrapped { types, parts, .. } => self.parts(parts, types, on, other),
            Case::Object { target, fields } => self.object(on, target.as_ref(), fields, other),

            Case::Variant { of, name, types, parts } => {
                let shape = Shape::Variant { of: of.clone(), name: name.clone() };
                self.variant(shape, parts, types, on, other);
            }
            Case::List { .. } => self.list(case, on, other),
            Case::Either(all) => {
                self.first_of(all, other, |writer, case, other| writer.case(case, on, other));
            }
        }
    }

    /// Test the checked literal, including any conversion required by the subject's type.
    fn same_value(&mut self, value: &Expr, on: Slot, other: Way) {
        let like = self.value(value);
        let is_it = self.compared(Comparison::Equal, on, like);
        self.unless(is_it, other);
    }

    /// Goes `other` unless the value is this one.
    fn is_like(&mut self, what: Make, ty: Type, on: Slot, other: Way) {
        let like = self.make(what, ty);
        let on = match self.slots[on].ty {
            Type::Sized(size) => {
                self.call(Does::As, vec![on], if size.is_float() { Type::Float } else { Type::Int })
            }
            _ => on,
        };
        let is_it = self.compared(Comparison::Equal, on, like);
        self.unless(is_it, other);
    }

    /// Test the class before reading any of its fields. Each field names the original value.
    fn object(
        &mut self,
        on: Slot,
        target: Option<&Type>,
        fields: &[(String, Type, Case)],
        other: Way,
    ) {
        let mut object = on;
        if let Some(target) = target {
            let is_it = self.call(Does::IsInstance(target.clone()), vec![on], Type::Bool);
            self.unless(is_it, other);
            if !fields.is_empty() {
                object = self.call(Does::As, vec![on], target.clone());
            }
        }

        for (field, ty, part) in fields {
            let value = self.part(object, Link::Field(field.clone()), ty.clone());
            self.case(part, value, other);
        }
    }

    /// Takes a value apart, or goes `other`.
    fn opens(&mut self, on: Slot, shape: Shape, parts: Vec<Option<Slot>>, other: Way) {
        let no = self.block(|writer| writer.leave(other, None));
        self.push(Step::Open { on, shape, parts, no });
    }

    /// The parts of a tuple.
    fn parts(&mut self, parts: &[Case], types: &[Type], on: Slot, other: Way) {
        for (at, (part, ty)) in parts.iter().zip(types).enumerate() {
            if !matches!(part, Case::Any) {
                let slot = self.part(on, Link::Part(at), ty.clone());
                self.case(part, slot, other);
            }
        }
    }

    /// One of an enum, with its parts.
    fn variant(&mut self, shape: Shape, parts: &[Case], types: &[Type], on: Slot, other: Way) {
        if let (Some(union), Shape::Variant { name, .. }) = (self.slots[on].ty.union(), &shape) {
            let selected = union.members.iter().find(|ty| ty.tag() == *name).cloned();
            if let Some(ty @ Type::Class(..)) = selected {
                let used = parts.iter().any(|part| !matches!(part, Case::Any));
                let payload = used.then(|| self.slot(ty));

                self.opens(on, shape, vec![payload], other);
                if let Some(payload) = payload {
                    self.parts(parts, types, payload, other);
                }
                return;
            }
        }

        let slots: Vec<_> = parts
            .iter()
            .zip(types)
            .map(|(part, ty)| (!matches!(part, Case::Any)).then(|| self.part_of_variant(ty)))
            .collect();

        self.opens(on, shape, slots.clone(), other);
        for (part, slot) in parts.iter().zip(slots) {
            if let Some(slot) = slot {
                self.case(part, slot, other);
            }
        }
    }

    /// A slot for a part of an enum, which may stand right in it.
    fn part_of_variant(&mut self, ty: &Type) -> Slot {
        let slot = self.slot(ty.clone());
        self.slots[slot].is_part = matches!(ty, Type::Own(_));
        slot
    }

    /// A list with so many items, or with at least so many.
    fn list(&mut self, case: &Case, on: Slot, other: Way) {
        let (Case::List { before, rest, after }, Type::List(item)) =
            (case, self.slots[on].ty.clone())
        else {
            self.misses("the items of this case");
            return;
        };

        let count = self.call(Does::Count, vec![on], Type::Int);
        let needed = self.int((before.len() + after.len()) as i64);
        let op = if rest.is_some() { Comparison::GreaterOrEqual } else { Comparison::Equal };
        let is_it = self.compared(op, count, needed);
        self.unless(is_it, other);

        // The last ones count from the end.
        let last = after.len() as i64;
        let from_end = after.iter().zip(-last..);
        for (case, at) in before.iter().zip(0..).chain(from_end) {
            if !matches!(case, Case::Any) {
                let at = self.int(at);
                let slot = self.part(on, Link::Item(at), (*item).clone());
                self.case(case, slot, other);
            }
        }

        if let Some(Some(var)) = rest {
            let (from, last) = (self.int(before.len() as i64), self.int(last));
            let to = self.call(Does::Compute(Op::Subtract), vec![count, last], Type::Int);
            let does = Does::Slice { has: [true, true, false] };
            let others = self.call(does, vec![on, from, to], self.slots[on].ty.clone());
            self.name(*var, others);
        }
    }
}
