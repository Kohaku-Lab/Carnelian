//! An item, or a stretch of items.

use crate::check::checker::Checker;
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::Type;

impl Checker {
    /// `of[at]`.
    pub fn index(&mut self, of: &tree::Expr, at: &tree::Expr) -> (ExprKind, Type) {
        let whole = of.span.to(at.span);
        let of = self.index_receiver(of);
        self.index_on(of, at, whole)
    }

    /// The checked container of an item read or assignment.
    pub fn index_receiver(&mut self, of: &tree::Expr) -> Expr {
        let mut of = self.value(of);
        self.inner_shape(&mut of);
        of
    }

    /// A lookup on a receiver whose type is already known at the access.
    pub fn index_on(&mut self, of: Expr, at: &tree::Expr, whole: Span) -> (ExprKind, Type) {
        if of.ty == Type::Broken {
            self.value(at);
            return self.broken();
        }

        if let Some(one) = self.special_item(&of, at, whole) {
            return (one.kind, one.ty);
        }
        if let Type::Dict(..) = of.ty {
            return self.at_key(of, at);
        }

        if of.ty == Type::Str {
            let at = self.place(at);
            return (ExprKind::Index { of: Box::new(of), at: Box::new(at) }, Type::Str);
        }

        if let Type::Tuple(parts) = of.ty.clone() {
            return self.part_at(of, &parts, at);
        }
        if let Some(parts) = self.tuple_fields(&of.ty) {
            return self.part_at(of, &parts, at);
        }

        if let Type::Rust(owner) = &of.ty {
            if self.has_positional_fields(&owner.path) {
                return self.read_position(of, at);
            }
            return self.foreign_index(of, at);
        }
        if of.ty == Type::Bytes {
            let at = self.place(at);
            return (ExprKind::Index { of: Box::new(of), at: Box::new(at) }, Type::Int);
        }
        let item = self.need_list(&of, "an item is taken from");
        let at = self.place(at);

        (ExprKind::Index { of: Box::new(of), at: Box::new(at) }, item)
    }

    /// `of[from:to]` or `of[from:to:step]`.
    pub fn slice(
        &mut self,
        of: &tree::Expr,
        from: &Option<Box<tree::Expr>>,
        to: &Option<Box<tree::Expr>>,
        step: &Option<Box<tree::Expr>>,
    ) -> (ExprKind, Type) {
        let of = self.value(of);
        let ty = match of.ty {
            Type::Tuple(_) => {
                return self.tuple_slice(of, from.as_deref(), to.as_deref(), step.as_deref())
            }
            Type::Bytes => Type::Bytes,
            Type::Rust(_) if self.byte_slice(&of.ty) => Type::Bytes,
            Type::Str => Type::Str,
            _ => Type::List(Box::new(self.need_list(&of, "a slice is taken from"))),
        };

        let from = from.as_ref().map(|one| Box::new(self.endpoint(one)));
        let to = to.as_ref().map(|one| Box::new(self.endpoint(one)));
        let step = step.as_ref().map(|one| Box::new(self.endpoint(one)));

        (ExprKind::Slice { of: Box::new(of), from, to, step }, ty)
    }

    /// A fixed slice keeps the types of the selected fields, in slice order.
    fn tuple_slice(
        &mut self,
        of: Expr,
        from: Option<&tree::Expr>,
        to: Option<&tree::Expr>,
        step: Option<&tree::Expr>,
    ) -> (ExprKind, Type) {
        let span = of.span;
        let mut waiting = Vec::new();
        let items = self.tuple_slots(of, &mut waiting);
        let n = items.len() as i64;
        let stride = self.tuple_bound(step, 1);
        if stride == 0 {
            self.wrong(Kind::Type, step.map_or(span, |s| s.span), "a slice step cannot be zero");
            return self.broken();
        }

        let (low, high) = if stride > 0 { (0, n) } else { (-1, n - 1) };
        let mut bound = |value, default| {
            let Some(value) = value else { return default };
            let at = self.tuple_bound(Some(value), default);
            if at < 0 {
                (at + n).max(low)
            } else {
                at.min(high)
            }
        };

        let mut at = bound(from, if stride > 0 { low } else { high });
        let stop = bound(to, if stride > 0 { high } else { low });
        let mut selected = Vec::new();
        while if stride > 0 { at < stop } else { at > stop } {
            selected.push(items[at as usize].clone());
            at = at.saturating_add(stride);
        }

        if selected.is_empty() {
            self.wrong(
                Kind::Type,
                span,
                "this slice gives an empty tuple, which is not supported yet",
            );
            return self.broken();
        }
        self.tuple_from_slots(selected, waiting, span)
    }

    /// The compiler must know which fields occur in the result type.
    fn tuple_bound(&mut self, at: Option<&tree::Expr>, default: i64) -> i64 {
        let Some(at) = at else { return default };
        let value = self.value_as(at, Some(&Type::Int));
        if let Some(ExprKind::Int(number)) = self.worked_out(&value) {
            return number;
        }

        let why = "a tuple slice needs constant integer bounds and step to know its result type";
        self.wrong_type(
            at.span,
            why.to_owned(),
            "slice a list for a variable bound",
            "list(t)[i:]".to_owned(),
        );
        default
    }

    /// An unbounded slice endpoint clips, unlike a single index.
    fn endpoint(&mut self, at: &tree::Expr) -> Expr {
        if self.numbers.integer() == Type::BigInt {
            let value = self.expected(at, &Type::BigInt, |given| {
                format!("a slice position is int, and this is {given}")
            });
            return self.bound(value);
        }
        self.place(at)
    }

    /// The number of a place in a list.
    pub fn place(&mut self, at: &tree::Expr) -> Expr {
        if self.numbers.integer() == Type::BigInt {
            let value = self.expected(at, &Type::BigInt, |given| {
                format!("a place in a list is int, and this is {given}")
            });
            return self.position(value);
        }
        self.expected(at, &Type::Int, |given| {
            format!("a place in a list is int, and this is {given}")
        })
    }
}
