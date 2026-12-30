//! What is true.

use crate::lower::declarations::{asked_place, Lowerer};
use crate::lower::forms::{Expr, Helper, Sign, Stmt, StmtKind};
use crate::lower::names::variant_name;
use crate::lower::plan::can_borrow_hold;
use crate::lower::stepped::is_shared;
use crate::lower::types::{any_name, owned};
use crate::lower::values::{text, Lowered, Rep};
use crate::program::{self, Comparison, ExprKind, VarId};
use crate::types::{Size, Type};

impl Lowerer<'_> {
    /// `{ let var = value; body }`, or `{ value; body }` when `var` is unused.
    pub(super) fn hold(&mut self, var: VarId, value: &program::Expr, body: &program::Expr) -> Expr {
        let span = value.span;
        let kind = match self.plan.is_used(var) {
            true => StmtKind::Let {
                mutable: false,
                name: self.plan.rust(var),
                ty: None,
                value: Some(if self.plan.changes(var) {
                    self.reps[var] = Rep::MutRef;
                    self.lend(value)
                } else if can_borrow_hold(var, value, body, |one| self.plan.is_last(one)) {
                    let made = self.value(value);
                    match made.rep {
                        Rep::New | Rep::Plain => made.expr,
                        Rep::Place => {
                            self.reps[var] = Rep::Ref;
                            made.expr.borrow()
                        }
                        rep => {
                            self.reps[var] = rep;
                            made.expr
                        }
                    }
                } else {
                    self.owned(value)
                }),
            },
            false if value.ty == Type::None => StmtKind::Value(self.plain(value)),
            false => StmtKind::Unused(self.plain(value)),
        };
        let mut lines = vec![Stmt { kind, span }];

        // One block is enough for several values.
        let last = match self.owned(body) {
            Expr::Block { body, value } => {
                lines.extend(body);
                value
            }
            last => Box::new(last),
        };
        Expr::Block { body: lines, value: last }
    }

    /// Matches an enum variant without extracting or moving its fields.
    pub fn is_variant(&mut self, of: &program::Expr, variant: &str) -> Expr {
        let pattern = format!("{}::{} {{ .. }}", owned(of.ty.bare()), variant_name(variant));
        let pattern =
            if matches!(of.ty, Type::Maybe(_)) { format!("Some({pattern})") } else { pattern };
        let args = vec![self.plain(of), Expr::Name(pattern)];
        Expr::Call { function: "matches!".to_owned(), args }
    }

    /// Asks the object itself whether the target is its type or a class above it.
    pub fn is_instance(&mut self, of: &program::Expr, target: &Type) -> Expr {
        let Type::Any(name, class) = &of.ty else { unreachable!("a dynamic type test") };
        let id = Expr::Call {
            function: format!("std::any::TypeId::of::<{}>", owned(target)),
            args: Vec::new(),
        };
        let function = format!("{}::__crn_is", any_name(name, *class));
        Expr::Call { function, args: vec![self.read(of), id] }
    }

    /// Whether a value counts as true.
    pub fn truth(&mut self, value: &program::Expr) -> Expr {
        let differs = Sign::Comparison(Comparison::Differs);

        match &value.ty {
            Type::Int => Expr::binary(self.plain(value), differs, Expr::Int(0)),
            Type::Float => Expr::binary(self.plain(value), differs, Expr::Float(0.0)),
            Type::BigInt => {
                Expr::binary(self.plain(value).method("bits", vec![]), differs, Expr::Int(0))
            }
            Type::Maybe(inner) => self.truth_inside(value, inner),
            _ => self.looked_through(value).method("is_empty", vec![]).turned(),
        }
    }

    /// `left op right`.
    pub fn compared(
        &mut self,
        op: Comparison,
        left: &program::Expr,
        right: &program::Expr,
    ) -> Expr {
        let sign = Sign::Comparison(op);
        if let Some(made) = self.compared_length(op, left, right) {
            return made;
        }
        let is_equality = matches!(op, Comparison::Equal | Comparison::Differs);
        if is_equality {
            if let Some(expr) = self.compared_known(sign, left, right) {
                return expr;
            }
        }

        match (&left.ty, &right.ty) {
            (Type::BigInt, Type::Float) | (Type::Float, Type::BigInt) => {
                let reversed = left.ty == Type::Float;
                Self::compare_big(sign, self.read(left), self.read(right), reversed)
            }

            // The helper gives a float that stands to zero as the int stands to the float.
            (Type::Int, Type::Float) => {
                let args = vec![self.plain(left), self.plain(right)];
                Expr::binary(self.help(Helper::Exact, args), sign, Expr::Float(0.0))
            }
            (Type::Float, Type::Int) => {
                let args = vec![self.plain(right), self.plain(left)];
                Expr::binary(Expr::Float(0.0), sign, self.help(Helper::Exact, args))
            }

            (Type::Maybe(_), _) => Expr::binary(self.read(left), sign, self.read(right)),
            (Type::Str, _) => compare_text(op, self.value(left), self.value(right)),

            (Type::Set(_), _) if !is_equality => {
                Self::compare_sets(op, self.plain(left), self.read(right))
            }
            (Type::List(_) | Type::Bytes, _) if !is_equality => {
                Expr::binary(self.read_exactly(left), sign, self.read_exactly(right))
            }

            (ty, _) if ty.is_plain() => Expr::binary(self.plain(left), sign, self.plain(right)),
            _ => {
                let (left, right) = (self.value(left), self.value(right));
                match (left.rep, right.rep) {
                    (Rep::New, Rep::New) => Expr::binary(left.expr, sign, right.expr),
                    _ => Expr::binary(left.seen(), sign, right.seen()),
                }
            }
        }
    }

    /// A comparison of two sets by inclusion or equality.
    pub fn compare_sets(op: Comparison, left: Expr, right: Expr) -> Expr {
        let method = match op {
            Comparison::Less => "is_proper_subset",
            Comparison::LessOrEqual => "is_subset",
            Comparison::Greater => "is_proper_superset",
            Comparison::GreaterOrEqual => "is_superset",
            _ => return Expr::binary(left, Sign::Comparison(op), right),
        };
        left.method(method, vec![right])
    }

    /// `item in of`.
    pub fn contains(&mut self, of: &program::Expr, item: &program::Expr) -> Expr {
        if of.ty == Type::Str {
            let item = text(self.value(item));
            return self.plain(of).method("contains", vec![item]);
        }

        if let Type::Dict(..) = of.ty {
            let key = self.key(item);
            return self.plain(of).method("contains_key", vec![key]);
        }

        if let Type::Set(_) = of.ty {
            let key = self.key(item);
            return self.plain(of).method("contains", vec![key]);
        }

        self.in_list(of, item)
    }

    /// Whether a list or a sequence of bytes contains an item.
    fn in_list(&mut self, of: &program::Expr, item: &program::Expr) -> Expr {
        if let program::ExprKind::List(items) = &of.kind {
            let literal = |one: &program::Expr| matches!(one.kind, program::ExprKind::Text(_));
            if item.ty == Type::Str && items.iter().all(literal) {
                let words = Expr::Array(items.iter().map(|one| self.plain(one)).collect());
                return words.method("contains", vec![text(self.value(item)).borrow()]);
            }
        }

        // The numbers of bytes, and others with only so much room, are compared as ints.
        let size = match &of.ty {
            Type::Bytes => Some(Size::U8),
            Type::List(inner) => match (&**inner, item.ty.is_number()) {
                (Type::Sized(size), true) => Some(*size),
                _ => None,
            },
            _ => None,
        };

        let list = match self.plain(of) {
            Expr::Items(items) => Expr::Array(items),
            list => list,
        };
        if let Some(size) = size {
            return self.contains_size(list, size, item);
        }

        match &item.ty {
            ty if ty.is_slice() || program::by_steps() && is_shared(ty) => {
                let item = self.value(item).seen();
                self.contains_slice(list, item, ty)
            }
            ty if ty.is_plain() => list.method("contains", vec![self.plain(item).borrow()]),
            Type::Maybe(_) => list.method("contains", vec![self.owned(item).borrow()]),
            _ => list.method("contains", vec![self.read(item)]),
        }
    }

    /// Membership by comparison with a borrowed value.
    pub fn contains_slice(&mut self, list: Expr, item: Expr, ty: &Type) -> Expr {
        let one = self.plan.free("one");
        let mut value = Expr::Name(one.clone());
        if program::by_steps() && is_shared(ty) {
            value = value.method("borrow", vec![]).deref().borrow();
        }

        let equal = Sign::Comparison(Comparison::Equal);
        let value = Expr::binary(value, equal, item);
        let closure = Expr::Closure { params: vec![one], value: Box::new(value) };
        list.method("iter", vec![]).method("any", vec![closure])
    }

    /// Whether a number is in a list of numbers with only so much room.
    fn contains_size(&mut self, list: Expr, size: Size, item: &program::Expr) -> Expr {
        let one = self.plan.free("one");
        let equal = Sign::Comparison(Comparison::Equal);
        let (left, right) = (Expr::Name(one.clone()).deref(), self.plain(item));

        let value = match size {
            Size::U64 | Size::Usize => {
                let right = Expr::call("Ok", right);
                Expr::binary(Expr::call("i64::try_from", left), equal, right)
            }
            Size::F32 => Expr::binary(Expr::call("f64::from", left), equal, right),
            _ => Expr::binary(Expr::call("i64::from", left), equal, right),
        };
        let closure = Expr::Closure { params: vec![one], value: Box::new(value) };
        list.method("iter", vec![]).method("any", vec![closure])
    }

    /// Compares an unbound `Known(opt)` against a plain value via `opt.as_ref() == Some(&v)`
    /// to avoid an unnecessary `.unwrap()`.
    fn compared_known(
        &mut self,
        sign: Sign,
        left: &program::Expr,
        right: &program::Expr,
    ) -> Option<Expr> {
        if left.ty != right.ty || matches!(left.ty, Type::Any(..)) {
            return None;
        }
        let is_unbound = |expr: &program::Expr| {
            matches!(expr.ty, Type::Maybe(_))
                && asked_place(expr).is_none_or(|place| !self.asked.contains_key(&place))
        };

        if let ExprKind::Known(inner) = &left.kind {
            if is_unbound(inner) && !matches!(right.kind, ExprKind::Known(_)) {
                let rhs = Expr::call("Some", self.read_exactly(right));
                return Some(Expr::binary(self.read(inner), sign, rhs));
            }
        }

        if let ExprKind::Known(inner) = &right.kind {
            if is_unbound(inner) && !matches!(left.kind, ExprKind::Known(_)) {
                let lhs = Expr::call("Some", self.read_exactly(left));
                return Some(Expr::binary(lhs, sign, self.read(inner)));
            }
        }
        None
    }
}

/// A comparison of texts, borrowing both as `str` when their representations differ.
fn compare_text(op: Comparison, left: Lowered, right: Lowered) -> Expr {
    let direct = match (left.rep, right.rep) {
        (Rep::Ref, other) => matches!(other, Rep::Ref | Rep::Slice),
        (_, other) => other != Rep::Ref,
    };
    let sign = Sign::Comparison(op);
    if direct && matches!(op, Comparison::Equal | Comparison::Differs) {
        Expr::binary(left.expr, sign, right.expr)
    } else {
        Expr::binary(text(left), sign, text(right))
    }
}
