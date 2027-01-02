//! Indexed values and borrowed parts of Rust objects.

use crate::check::checker::Checker;
use crate::check::crates::calls::{Called, Written};
use crate::check::crates::traits::{fits, shape_of, DEEP};
use crate::diagnostics::{Diagnostic, Kind};
use crate::imports::{Impl, Receiver, Shape, Signature};
use crate::program::{Expr, ExprKind, RustCall, RustName};
use crate::syntax::tree;
use crate::types::{Chosen, Type};

/// The standard shared indexing trait.
const INDEX: &str = "std::ops::Index";

impl Checker {
    /// Whether a subscript calls the shared indexing trait rather than naming a writable place.
    pub fn read_only_index(call: &RustCall) -> bool {
        matches!(&call.name,RustName::OfTrait(path,method) if path==INDEX && method=="index")
    }

    /// A Rust subscript calls `Index::index` with one positional argument.
    pub fn foreign_index(&mut self, of: Expr, at: &tree::Expr) -> (ExprKind, Type) {
        let mut options = Vec::new();
        let rules = self.all_apis().flat_map(|api| &api.impls);
        for rule in rules.filter(|rule| rule.of == INDEX) {
            if let Some(option) = self.index_method(rule, &of.ty) {
                if !options.contains(&option) {
                    options.push(option);
                }
            }
        }

        let mut checked = None;
        if options.len() != 1 {
            let (ty, input) = self.index_input(at);
            if ty == Type::Broken {
                return self.broken();
            }

            self.pick_index(&mut options, &ty);
            if options.len() != 1 {
                let message = format!("cannot read an item of {} using {ty} as the key", of.ty);
                self.wrong(Kind::Type, at.span, message);
                return self.broken();
            }
            checked = input;
        }

        let (signature, known) = options.remove(0);
        let path = RustName::OfTrait(INDEX.into(), "index".into());
        let called = Called { name: "index", of: Some(of), known, path };
        let args = [tree::Arg { name: None, value: at.clone() }];
        let written = Written { args: &args, brackets: None, wanted: None, call: at };
        self.ordinary_call(called, &Ok(signature), written, checked)
    }

    /// The shared method described by an implementation of `Index<Key, Output = Item>`.
    fn index_method(&self, rule: &Impl, of: &Type) -> Option<(Signature, Chosen)> {
        let mut known = Chosen::new();
        if !fits(&rule.target, of, &mut known) {
            return None;
        }
        let key = rule.item.clone()?;
        let output = rule.associated.get("Output")?.clone();
        let lent = output.clone().lent()?;
        let gives = if lent.is_reference() { lent } else { Shape::Seen(Box::new(output)) };

        let mut method = Signature::direct(Some(Receiver::Looks), gives);
        method.params.push(("key".into(), key));
        method.open = rule.open.clone();
        method.lends_itself = self.type_of_shape(&method.gives, &known)?.foreign().is_some();
        let bounds: Vec<_> =
            method.open.iter().filter(|one| known.contains_key(&one.name)).cloned().collect();
        self.resolve_bounds(&bounds, &mut known, DEEP).ok()?;
        self.meets(&bounds, &known, DEEP).then_some((method, known))
    }

    /// A literal supplies its numeric kind for selection and takes its width from the method.
    fn index_input(&mut self, at: &tree::Expr) -> (Type, Option<Expr>) {
        let literal = match &at.kind {
            tree::ExprKind::Unary(tree::Unary::Negative, inner) => &inner.kind,
            kind => kind,
        };

        match literal {
            tree::ExprKind::Int(_) => (self.numbers.integer(), None),
            tree::ExprKind::Float(_) => (self.numbers.floating(), None),
            _ => {
                let key = self.value(at);
                (key.ty.clone(), Some(crate::check::values::widened(key)))
            }
        }
    }

    /// An overloaded index prefers the exact Rust key over an argument conversion.
    fn pick_index(&self, options: &mut Vec<(Signature, Chosen)>, key: &Type) {
        let exact = shape_of(key);
        if options.iter().any(|(sig, _)| sig.params[0].1 == exact) {
            options.retain(|(sig, _)| sig.params[0].1 == exact);
        } else {
            let key = key.widened();
            options.retain(|(sig, known)| {
                let wanted = self.type_of_shape(&sig.params[0].1, known);
                wanted.is_some_and(|ty| ty.takes(key) || ty.is_number() && key.is_number())
            });
        }
    }

    /// A call on a borrowed value leaves its source in place while evaluating arguments.
    pub(in crate::check::crates) fn check_borrowed_receiver(&mut self, call: &RustCall) {
        let Some(of) = &call.of else { return };
        if call.receiver != Some(Receiver::Looks)
            || call.args.is_empty()
            || !of.ty.foreign().is_some_and(|t| t.borrows)
        {
            return;
        }

        let owners = self.owners(of);
        let changes = |place: &Expr| {
            of.is_touched_by(place) || place.root().is_some_and(|var| owners.contains(&var))
        };
        for arg in &call.args {
            if arg.changed_places().into_iter().any(changes) {
                let why = "this changes the object while it is borrowed for this call";
                let wrong = Diagnostic::new(Kind::Type, arg.span, why);
                self.found.push(wrong.or("do the change before borrowing", "first = ..."));
            }
        }
    }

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
        let wrong = wrong.or("or drop it on purpose", format!("_ = {source}"));
        self.found.push(wrong.edit(self.dropped(written.span)));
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

/// Whether a value is a part of something, to be changed on this line.
pub(super) fn gives_part(value: &Expr) -> bool {
    matches!(&value.kind, ExprKind::Rust(call) if call.gives_part())
}
