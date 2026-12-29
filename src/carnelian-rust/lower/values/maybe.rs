//! Values that may be `None`.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Sign};
use crate::lower::types::owned;
use crate::lower::values::{text, Rep};
use crate::program::{self, Comparison, ExprKind};
use crate::types::Type;

impl Lowerer<'_> {
    /// A value that may be `None`, as one that is only looked at. `inner` is its type otherwise.
    pub fn read_maybe(&mut self, value: &program::Expr, inner: &Type) -> Expr {
        match &value.kind {
            ExprKind::Nothing => Expr::name("None"),
            ExprKind::Some(one) => Expr::call("Some", self.read_exactly(one)),
            _ => {
                let made = self.value(value);
                match made.rep {
                    Rep::Inside => made.expr,
                    _ => look_inside(made.expr, inner),
                }
            }
        }
    }

    /// A value with the very type of a parameter that is only read. Rust does not adapt it in a `Some`.
    pub fn read_exactly(&mut self, value: &program::Expr) -> Expr {
        match value.ty {
            Type::Str => text(self.value(value)),
            Type::List(_) | Type::Bytes => {
                let made = self.value(value);
                match made.rep {
                    Rep::Slice if !matches!(made.expr, Expr::Bytes(_)) => made.expr,
                    _ => made.expr.method("as_slice", vec![]),
                }
            }
            _ => self.read(value),
        }
    }

    /// `None` with its type, where nothing else says it.
    pub fn typed_none(&self, ty: &Type) -> Expr {
        Expr::Name(format!("None::<{}>", owned(ty.bare())))
    }

    /// A value of type `ty` that could be `None`, where it is not.
    pub fn known(&mut self, value: &program::Expr, ty: &Type) -> (Expr, Rep) {
        if let ExprKind::Local(var) = value.kind {
            if let Some(rep) = self.asked.get(&var) {
                return (Expr::Name(self.plan.rust(var)), *rep);
            }
        }

        let (expr, rep) = self.inside(value, ty);
        (expr.method("unwrap", vec![]), rep)
    }

    /// An `Option` with a value of type `ty` or a reference to it, and how what is in it is held.
    pub fn inside(&mut self, value: &program::Expr, ty: &Type) -> (Expr, Rep) {
        let made = self.value(value);

        match made.rep {
            Rep::Plain | Rep::New => (made.expr, made.rep),
            Rep::Inside => (made.expr, reference(ty)),
            _ => (look_inside(made.expr, ty), reference(ty)),
        }
    }

    /// Whether a value is there and counts as true. `inner` is its type then.
    pub fn truth_inside(&mut self, value: &program::Expr, inner: &Type) -> Expr {
        let name = self.plan.free("one");
        let one = Expr::Name(name.clone());
        let differs = Sign::Comparison(Comparison::Differs);

        let holds = match inner {
            Type::Class(..)
            | Type::Rust(_)
            | Type::Enum(_)
            | Type::Tuple(_)
            | Type::Distinct(..) => return self.plain(value).method("is_some", vec![]),

            Type::Bool => one,
            Type::Int => Expr::binary(one, differs, Expr::Int(0)),
            Type::Sized(size) if !size.is_float() => Expr::binary(one, differs, Expr::Int(0)),
            Type::Sized(_) => Expr::binary(one, differs, Expr::Float(0.0)),
            Type::Float => Expr::binary(one, differs, Expr::Float(0.0)),
            _ => one.method("is_empty", vec![]).turned(),
        };

        let closure = Expr::Closure { params: vec![name], value: Box::new(holds) };
        self.read(value).method("is_some_and", vec![closure])
    }
}

/// How a reference to a value of this type is held.
fn reference(ty: &Type) -> Rep {
    match ty {
        ty if ty.is_slice() => Rep::Slice,
        _ => Rep::Ref,
    }
}

/// `Option<&T>` for an `Option<T>` that somebody has. `inner` is the type of the value in it.
pub fn look_inside(value: Expr, inner: &Type) -> Expr {
    match inner {
        ty if ty.is_slice() => value.method("as_deref", vec![]),
        _ => value.method("as_ref", vec![]),
    }
}
