//! What a function of a crate gets.

use crate::imports::{CallKind, Closure, Shape};
use crate::program::{Expr, ExprKind, FileCall, Mode, RustCall, RustName};
use crate::steps::closures::rename;
use crate::steps::writer::Writer;
use crate::steps::{Does, Kind, Make, Slot};
use crate::types::Type;

impl Writer {
    /// All arguments are ready before Rust takes ownership of the ones it cannot copy.
    pub(super) fn crate_inputs(&mut self, call: &RustCall, result: &Type) -> Vec<Slot> {
        let values = call.values();
        let shapes = call.of.iter().map(|_| None).chain(call.takes.iter().map(Some));
        let mut args: Vec<_> =
            values.iter().zip(shapes.clone()).map(|(v, s)| self.crate_value(v, s)).collect();
        if call.drops_resource() || matches!(call.name, RustName::Future) {
            return vec![self.hands_over(args[0])];
        }
        let inputs = args.iter().skip(usize::from(call.of.is_some()));
        for ((value, shape), &slot) in call.args.iter().zip(&call.takes).zip(inputs) {
            self.callback(value, shape, slot);
        }

        if matches!(call.name, RustName::OfFile(FileCall::Drop | FileCall::Lines)) {
            return args;
        }

        for (at, ((slot, value), shape)) in args.iter_mut().zip(values).zip(shapes).enumerate() {
            if let Some(Shape::Function(wants)) = shape {
                if wants.bounds.is_static && matches!(value.kind, ExprKind::Closure(_)) {
                    self.slots[*slot].kind = Kind::Retained;
                    self.slots[*slot].is_own = true;
                }
            }

            if matches!(shape, Some(Shape::Open(_))) {
                continue;
            }

            if call.consumes_object(at, value)
                || matches!(value.kind, ExprKind::Give(_) | ExprKind::Own(_))
                    && matches!(&value.ty, Type::Rust(ty) if !ty.is_clone)
            {
                *slot = self.hands_over(*slot);
                continue;
            }

            if value.root().is_some_and(|root| call.looks_into.contains(&root))
                || shape.is_none()
                    && matches!(value.kind, ExprKind::Lend(_))
                    && matches!(call.gives, Shape::Type(..) | Shape::Iterator(_))
                    && result.foreign().is_some_and(|one| one.borrows)
            {
                *slot = self.loan(*slot, matches!(value.kind, ExprKind::Lend(_)));
            }
        }

        args
    }

    /// A direct once-only closure owns the foreign values it takes at creation.
    fn crate_input(&mut self, arg: &Expr, one: &Closure) -> Slot {
        if !one.bounds.is_static
            || one.bounds.kind != CallKind::FnOnce
            || !matches!(arg.kind, ExprKind::Closure(_))
        {
            return self.value(arg);
        }

        let around = std::mem::replace(&mut self.span, arg.span);
        let Some(mut what) = self.composed(&arg.kind) else { unreachable!() };
        if let Make::Closure { captures, body, once, .. } = &mut what {
            *once = true;

            for slot in captures {
                if let Some(arc) = self.reader(*slot) {
                    let ty = self.slots[*slot].ty.clone();
                    let mut prefix = self.block(|writer| {
                        let inside = writer.reader_view(arc, ty);
                        rename(body, *slot, inside);
                    });
                    prefix.append(body);
                    *body = prefix;
                    *slot = arc;
                    continue;
                }

                let ty = &self.slots[*slot].ty;
                if ty.foreign().is_some_and(|one| !one.is_copy)
                    || (one.bounds.send && (ty.is_container() || matches!(ty, Type::Class(..))))
                {
                    let given = self.hands_over(*slot);

                    if matches!(self.slots[given].ty, Type::Class(..) | Type::List(_)) {
                        self.slots[given].kind = Kind::WorkerRecord;
                    }
                    rename(body, *slot, given);
                    *slot = given;
                }
            }
        }

        let into = self.make(what, arg.ty.clone());
        self.span = around;
        into
    }

    /// A callback giving a Rust object by value transfers that result to its caller.
    fn crate_value(&mut self, value: &Expr, shape: Option<&Shape>) -> Slot {
        // A method borrows the named owner itself, not a new handle to its contents.
        if let (None, ExprKind::Lend(inner)) = (shape, &value.kind) {
            if let ExprKind::Local(var) = inner.kind {
                let slot = self.itself(var);
                if self.slots[slot].is_own && matches!(inner.ty, Type::Rust(_)) {
                    return slot;
                }
            }
        }

        let Some(Shape::Function(closure)) = shape else { return self.value(value) };
        let (ExprKind::Closure(_), Type::Function(sig)) = (&value.kind, &value.ty) else {
            return self.value(value);
        };
        let native = matches!(closure.gives, Shape::Type(..)) && matches!(sig.gives, Type::Rust(_));
        let own = native.then(|| sig.gives.clone());
        let outer = std::mem::replace(&mut self.gives_own, own);
        let slot = self.crate_input(value, closure);
        self.gives_own = outer;
        slot
    }

    /// A callback that Rust calls here takes the references supplied by the crate.
    fn callback(&mut self, value: &Expr, shape: &Shape, slot: Slot) {
        let (ExprKind::Closure(one), Shape::Function(wants)) = (&value.kind, shape) else {
            return;
        };
        if wants.bounds.is_static {
            return;
        }

        self.slots[slot].is_own = true;
        for (&param, shape) in one.params.iter().zip(&wants.takes) {
            let mode = match shape {
                Shape::TypeRef(..) => Mode::Read,
                Shape::TypeMut(..) => Mode::Mutable,
                _ => continue,
            };
            self.slots[param].given = Some(mode);
            self.slots[param].is_view = true;
        }
    }

    /// A source that stays as it is while somebody goes through it. A value never changes anyway.
    fn loan(&mut self, slot: Slot, changes: bool) -> Slot {
        let kept = &self.slots[slot];
        let list = matches!(kept.ty, Type::List(_));
        if kept.is_view || !list && !matches!(&kept.ty, Type::Rust(one) if !one.borrows) {
            return slot;
        }
        let loan = self.call(Does::Looks(changes), vec![slot], kept.ty.clone());
        self.slots[loan].is_view = true;
        loan
    }
}
