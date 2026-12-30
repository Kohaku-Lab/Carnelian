//! Values that may be `None`.

use crate::lower::declarations::{asked_place, Lowerer};
use crate::lower::forms::{Expr, Sign};
use crate::lower::plan::place as in_memory;
use crate::lower::stepped::is_shared;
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
                let boxed = self.is_boxed_field(value);
                let made = self.value(value);
                match made.rep {
                    Rep::Inside => made.expr,
                    _ if boxed => made.expr.method("as_deref", vec![]),
                    _ => look_inside(made.expr, inner),
                }
            }
        }
    }

    /// Lowers a constructor or field argument, boxing it into `Option<Box<T>>` when `is_boxed`.
    pub fn box_arg(&mut self, value: &program::Expr, is_boxed: bool) -> Expr {
        if !is_boxed {
            return self.owned(value);
        }
        if let Some((_, made)) = self.instead.as_ref().filter(|(at, _)| *at == in_memory(value)) {
            let expr = made.expr.clone();
            return match self.is_boxed_field(value) {
                true => expr,
                false => expr.method("map", vec![Expr::name("Box::new")]),
            };
        }

        match &value.kind {
            ExprKind::Nothing => Expr::name("None"),
            ExprKind::Some(inner) => Expr::call("Some", Expr::call("Box::new", self.owned(inner))),
            _ if self.is_boxed_field(value) => self.plain(value).method("clone", vec![]),
            _ => self.owned(value).method("map", vec![Expr::name("Box::new")]),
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
        if value.ty.union().is_some() {
            let variant = format!("{}::{}", owned(&value.ty), ty.tag());
            let given = self.value(value);
            let subject = match given.rep {
                Rep::Ref | Rep::MutRef => given.expr,
                _ => given.expr.borrow(),
            };
            let expr = Expr::Payload { value: Box::new(subject), variant };
            return if ty.is_plain() { (expr.deref(), Rep::Plain) } else { (expr, Rep::Ref) };
        }

        if let Some((name, rep)) = asked_place(value).and_then(|p| self.asked.get(&p)) {
            return (Expr::Name(name.clone()), *rep);
        }

        let (expr, rep) = self.inside(value, ty);
        (expr.method("unwrap", vec![]), rep)
    }

    /// An `Option` with a value of type `ty` or a reference to it, and how what is in it is held.
    pub fn inside(&mut self, value: &program::Expr, ty: &Type) -> (Expr, Rep) {
        let boxed = self.is_boxed_field(value);
        let made = self.value(value);

        match made.rep {
            Rep::Plain | Rep::New => (made.expr, made.rep),
            Rep::Inside => (made.expr, reference(ty)),
            _ if boxed => (made.expr.method("as_deref", vec![]), reference(ty)),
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
            Type::BigInt => Expr::binary(one.method("bits", vec![]), differs, Expr::Int(0)),
            Type::Sized(size) if !size.is_float() => Expr::binary(one, differs, Expr::Int(0)),
            Type::Sized(_) => Expr::binary(one, differs, Expr::Float(0.0)),
            Type::Float => Expr::binary(one, differs, Expr::Float(0.0)),
            _ if program::by_steps() && is_shared(inner) => {
                one.method("borrow", vec![]).method("is_empty", vec![]).turned()
            }
            _ => one.method("is_empty", vec![]).turned(),
        };

        let closure = Expr::Closure { params: vec![name], value: Box::new(holds) };
        self.read(value).method("is_some_and", vec![closure])
    }
}

/// `x.unwrap_or(other)` for `if x.is_some() { x.unwrap() } else { other }`, also the other way round. Each
/// side comes with whether it may be worked out for nothing. `is_direct` says that `other` costs nothing.
pub fn or_other(
    condition: &Expr,
    yes: (&Expr, bool),
    no: (&Expr, bool),
    is_direct: bool,
) -> Option<Expr> {
    let Expr::Method { on, name, args } = condition else {
        return None;
    };

    // The side that takes the value out, and the one that stands in for it.
    let (there, (other, is_safe)) = if name == "is_none" { (no.0, yes) } else { (yes.0, no) };
    let Expr::Method { on: of, name: unwrap, .. } = there else {
        return None;
    };
    let Expr::Name(of) = &**of else {
        return None;
    };
    if !is_safe || unwrap != "unwrap" || named(on) != Some(of) {
        return None;
    }

    let of = Expr::Name(of.clone());
    let of = match (name.as_str(), args.as_slice()) {
        ("is_some" | "is_none", []) => of,
        ("is_some_and", [Expr::Closure { params, value }]) => {
            let is_compared = is_direct && !matches!(**value, Expr::Not(_));
            let params =
                params.iter().map(|one| if is_compared { format!("&{one}") } else { one.clone() });
            let closure = Expr::Closure { params: params.collect(), value: value.clone() };
            of.method("filter", vec![closure])
        }
        _ => return None,
    };

    Some(if is_direct {
        of.method("unwrap_or", vec![other.clone()])
    } else {
        let closure = Expr::Closure { params: Vec::new(), value: Box::new(other.clone()) };
        of.method("unwrap_or_else", vec![closure])
    })
}

/// The name of an `Option`, also when only a reference to what is in it is taken.
fn named(value: &Expr) -> Option<&String> {
    match value {
        Expr::Name(name) => Some(name),
        Expr::Method { on, name, .. } if name == "as_deref" || name == "as_ref" => named(on),
        _ => None,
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
