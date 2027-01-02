//! Rust iterators and values that become iterators when the loop starts.

use crate::check::checker::Checker;
use crate::check::crates::calls::{only_lent, Called, Written};
use crate::check::crates::traits::{with_types, DEEP};
use crate::check::declarations::Choice;
use crate::diagnostics::Kind;
use crate::imports::{Receiver, Shape, Signature};
use crate::program::{Expr, ExprKind, RustCall, RustName};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::builtins::Function;
use crate::types::{Chosen, Type};

impl Checker {
    /// A method on a text supplied by exactly one of the imported traits.
    pub fn text_method(
        &mut self,
        of: &Expr,
        name: &tree::Name,
        how: Written,
    ) -> Option<(ExprKind, Type)> {
        if of.ty != Type::Str || crate::types::builtins::Method::named(&of.ty, &name.text).is_some()
        {
            return None;
        }

        let paths = self.taken.keys().filter_map(|key| self.taken_trait(key));
        let methods: std::collections::BTreeMap<_, _> = paths
            .filter_map(|path| {
                let one = self.rust_trait(path)?;
                if !one.on_text || !one.functions.contains_key(&name.text) {
                    return None;
                }
                Some((path.to_owned(), one.text.get(&name.text).cloned()))
            })
            .collect();

        let mut methods = methods.into_iter();
        let (path, sig) = methods.next()?;
        if let Some((other, _)) = methods.next() {
            let why =
                format!("both `{path}` and `{other}` provide `{}`; import only one", name.text);
            self.wrong(Kind::Type, name.span, why);
            return Some(self.broken());
        }

        let sig = sig?;
        let path = RustName::OfTrait(path, name.text.clone());
        let called = Called { path, name: &name.text, of: Some(of.clone()), known: Chosen::new() };
        Some(self.call_rust(called, &Ok(sig), how))
    }

    /// A text collected directly from a character iterator.
    pub fn collect_text(
        &mut self,
        of: &Expr,
        name: &tree::Name,
        how: Written,
    ) -> Option<(ExprKind, Type)> {
        if name.text != "collect" || how.wanted != Some(&Type::Str) || how.brackets.is_some() {
            return None;
        }
        if !matches!(self.iteration(of), Some((Shape::Char, false, _))) {
            return None;
        }
        let path = RustName::OfTrait("std::iter::Iterator".into(), name.text.clone());
        let call = Called { path, name: &name.text, of: Some(of.clone()), known: Chosen::new() };
        let sig = Signature::direct(Some(Receiver::UsesUp), Shape::OwnText);
        Some(self.call_rust(call, &Ok(sig), how))
    }

    /// The exact width required by a Rust range parameter.
    pub fn range_type(&self, args: &[Shape], known: &Chosen) -> Option<Type> {
        let [arg] = args else { return None };
        let element = match arg {
            Shape::Int(size) if size != "i64" => Type::Sized(crate::types::Size::named(size)?),
            other => self.type_of_shape(other, known)?,
        };
        self.rust_type("std::ops::Range", vec![element])
    }

    /// An integer range only in a Rust argument position that expects one.
    pub fn range_argument(
        &mut self,
        written: &tree::Expr,
        wanted: &Type,
        choice: &mut Choice,
    ) -> Option<Expr> {
        let Type::Rust(of) = wanted else { return None };
        if of.path != "std::ops::Range" {
            return None;
        }
        let tree::ExprKind::Call { callee, args } = &written.kind else { return None };
        let tree::ExprKind::Name(name) = &callee.kind else { return None };
        if self.builtin_named(name) != Some(Function::Range) {
            return None;
        }

        let span = written.span;
        let [element] = of.args.as_slice() else { return None };
        element.learn(&Type::Int, &choice.names, &mut choice.chosen);
        if !(1..=2).contains(&args.len()) || args.iter().any(|a| a.name.is_some()) {
            let why = "this function takes a range without a step";
            self.wrong_type(span, why.to_owned(), "use", "range(start, end)".to_owned());
            return Some(self.broken_at(span));
        }

        let is_int = matches!(element, Type::Int | Type::Param(_))
            || matches!(element, Type::Sized(size) if !size.is_float());
        if !is_int {
            self.wrong(Kind::Type, span, "range needs integer bounds");
            return Some(self.broken_at(span));
        }

        let ty = wanted.with(&choice.chosen);
        let mut ends = Vec::new();
        if args.len() == 1 {
            ends.push(Expr { kind: ExprKind::Int(0), ty: Type::Int, span });
        }
        for arg in args {
            ends.push(self.expected(&arg.value, &Type::Int, |actual| {
                format!("range counts with int, not {actual}")
            }));
        }
        Some(range(ty, ends, span))
    }

    /// The item of an iterator, or the item and conversion needed by `IntoIterator`.
    pub fn iteration(&self, value: &Expr) -> Option<(Shape, bool, Option<Type>)> {
        let of = value.ty.foreign()?;
        if let Some(item) = opaque_item(value) {
            let ty = of.args.first().cloned();
            return Some(iteration(item, false, ty));
        }

        for (path, convert) in [("std::iter::Iterator", false), ("std::iter::IntoIterator", true)] {
            let Some((rule, known)) = self.rule_for(&value.ty, path, DEEP) else { continue };
            let Some(item) = &rule.item else { continue };
            let ty = self.type_of_shape(item, &known);
            return Some(iteration(with_types(item, &known), convert, ty));
        }
        None
    }

    /// A reference inside an item's generic arguments cannot become its owned counterpart.
    pub fn check_item_storage(&mut self, item: &Shape, span: Span) {
        if item.has(&Shape::has_borrowed_argument) {
            let why = "this iterator gives a Rust type with a borrowed type argument";
            self.wrong_type(span, why.to_owned(), "return owned items from", "rust:".into());
        }
    }

    /// A Rust iterator whose failures must be handled as the items are visited.
    pub fn count_would_hide_errors(&self, value: &Expr) -> bool {
        self.must_iterate(value) && matches!(self.iteration(value), Some((Shape::Fallible(..), ..)))
    }

    /// Whether this Rust result must be consumed directly by a loop.
    pub fn must_iterate(&self, value: &Expr) -> bool {
        let adapter = value.ty.foreign().is_some_and(|ty| ty.holds_callback());
        !adapter && (opaque_item(value).is_some() || self.item_shape(&value.ty).is_some())
    }
}

/// The concrete language type of an item and its Rust representation, including any loan.
fn iteration(item: Shape, convert: bool, ty: Option<Type>) -> (Shape, bool, Option<Type>) {
    let gives = match &item {
        Shape::Fallible(inner, _) => inner.as_ref(),
        other => other,
    };
    let ty = ty.map(|ty| only_lent(gives, &ty));
    (item, convert, ty)
}

/// A Rust range literal whose bounds are evaluated once from left to right.
fn range(ty: Type, args: Vec<Expr>, span: Span) -> Expr {
    let gives = crate::check::crates::traits::shape_of(&ty);
    let Shape::Type(_, parts) = &gives else { unreachable!() };
    let takes = vec![parts[0].clone(); 2];

    let call = RustCall {
        name: RustName::Range,
        receiver: None,
        of: None,
        args,
        takes,
        gives,
        raises: false,
        types: Vec::new(),

        borrows: Vec::new(),
        looks_into: Vec::new(),
        temporary: None,
        is_async: false,
        must_use: None,
        exits: false,
    };

    Expr { kind: ExprKind::Rust(Box::new(call)), ty, span }
}

/// The item type of a call returning an unnamed iterator.
fn opaque_item(value: &Expr) -> Option<Shape> {
    match &value.kind {
        ExprKind::Rust(call) => match &call.gives {
            Shape::Iterator(item) => Some((**item).clone()),
            _ => None,
        },
        ExprKind::Handled { call, .. } => opaque_item(call),
        ExprKind::Hold { body, .. } => opaque_item(body),
        _ => None,
    }
}
