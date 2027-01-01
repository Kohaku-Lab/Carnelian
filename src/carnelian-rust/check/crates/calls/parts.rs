//! Parts of something that a crate gives to be changed. They stay on the line that asks for them.

use crate::check::checker::Checker;
use crate::diagnostics::{Diagnostic, Kind};
use crate::program::{Expr, ExprKind, RustCall};
use crate::source::Span;

impl Checker {
    /// Checks that a line does nothing with such a part but call its methods. `value` is what the line does, or
    /// a value in that, and `is_used` tells that this is the whole line or that a method is called on it.
    pub fn parts_stay(&mut self, value: &Expr, is_used: bool) {
        let call = match &value.kind {
            ExprKind::Rust(call) => call,
            _ => return value.children().into_iter().for_each(|one| self.parts_stay(one, false)),
        };
        if call.gives_part() && !is_used {
            self.part_is_kept(value, call);
        }

        // While a part is at hand, nobody else looks at the whole.
        let is_of_part = call.of.as_ref().is_some_and(|of| match &of.kind {
            ExprKind::Rust(of) => of.gives_part(),
            _ => false,
        });

        if let (true, Some(whole)) = (is_of_part, whole(call)) {
            let looks = |one: &&Expr| one.places().into_iter().any(|place| place.overlaps(whole));
            if let Some(arg) = call.args.iter().find(looks) {
                let message = "another part of this line changes this at the same time";
                let wrong = Diagnostic::new(Kind::Type, arg.span, message);
                self.found.push(wrong.or("do one of them on a line before", "first = ..."));
            }
        }

        call.of.iter().for_each(|of| match &of.kind {
            ExprKind::Lend(of) => self.parts_stay(of, true),
            _ => self.parts_stay(of, true),
        });
        call.args.iter().for_each(|one| self.parts_stay(one, false));
    }

    /// A crate call whose successful result must be used, even after handling its error.
    pub fn use_result(&mut self, value: &Expr, written: &crate::syntax::tree::Expr) {
        let mut inner = value;
        while let ExprKind::Hold { body, .. } | ExprKind::Handled { call: body, .. } = &inner.kind {
            inner = body;
        }
        let ExprKind::Rust(call) = &inner.kind else { return };
        if matches!(value.ty, crate::types::Type::None | crate::types::Type::Broken) {
            return;
        }

        let function = call.must_use.as_deref().filter(|_| !call.raises);
        let result = match &value.ty {
            crate::types::Type::Rust(ty) if !call.lends_reference() => {
                self.type_at(&ty.path).and_then(|one| one.must_use.as_deref())
            }
            _ => None,
        };
        let Some(reason) = function.or(result) else { return };

        let mut message = format!("this `{}` must be used", value.ty);
        if !reason.is_empty() {
            message.push_str(&format!(": {reason}"));
        }
        let source = crate::syntax::write_value(written);
        let wrong = Diagnostic::new(Kind::Type, written.span, message);
        let wrong = wrong.or("keep the result", format!("one = {source}"));
        let start = Span::new(written.span.start, written.span.start);
        let wrong = wrong.or("or drop it on purpose", format!("_ = {source}"));
        self.found.push(wrong.same(start, "_ = "));
    }

    /// Checks a line that is only a value. One that changes something new does nothing.
    pub fn part_alone(&mut self, value: &Expr) {
        let lost = match &value.kind {
            ExprKind::Hold { body, .. } => return self.part_alone(body),
            ExprKind::Handled { call, .. } => return self.part_alone(call),

            ExprKind::CallMethod { of, changes: true, .. } => {
                value.ty != crate::types::Type::None && of.is_temporary()
            }
            ExprKind::Rust(call) => {
                call.gives_part() && whole(call).is_some_and(|one| !one.is_place())
            }
            _ => false,
        };

        if lost {
            let message = "this has no name, so nobody would see the change".to_owned();
            self.wrong_type(value.span, message, "give it one first", "own = ...".to_owned());
        }
    }

    /// Says that a part is given to somebody or gets a name.
    fn part_is_kept(&mut self, value: &Expr, call: &RustCall) {
        let name = call.written();
        let message = format!("what `{name}` gives can only be changed on this line");
        let wrong = Diagnostic::new(Kind::Type, value.span, message);

        let root = whole(call).and_then(Expr::root).map(|var| self.vars[var].name.clone());
        self.found.push(match root {
            Some(whole) => {
                let write = format!("{whole}.{name}(...)");
                wrong.or(format!("end a line with it, and go on with `{whole}`"), write)
            }
            None => wrong.or("give the whole a name on a line before", "own = ..."),
        });
    }
}

/// What the first of these calls was called on.
fn whole(call: &RustCall) -> Option<&Expr> {
    let of = call.of.as_ref()?;
    let of = if let ExprKind::Lend(of) = &of.kind { of } else { of };
    match &of.kind {
        ExprKind::Rust(call) if call.gives_part() => whole(call),
        _ => Some(of),
    }
}
