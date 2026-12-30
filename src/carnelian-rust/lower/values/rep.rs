//! How a value is held.

use crate::lower::forms::Expr;
use crate::lower::names::copy_name;
use crate::lower::types::{any_name, is_part};
use crate::types::Type;

/// What the Rust of a value gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rep {
    /// A small value that is copied freely.
    Plain,
    /// Something new that nobody else has.
    New,
    /// Something that belongs to a name or to an object.
    Place,
    /// `&String`, `&Vec<T>` or a reference to an object.
    Ref,
    /// `&str`, `&[T]`, `&dyn T` or `&mut dyn T`.
    Slice,
    /// `&mut T`.
    MutRef,
    /// `Option<&T>`, where `T` is what a parameter that is only read would have.
    Inside,
}

impl Rep {
    /// How the field of an object that may be of any kind is held, which a method lends.
    pub fn lent(ty: &Type) -> Self {
        if is_part(ty) {
            Rep::Slice
        } else {
            Rep::Ref
        }
    }
}

/// The Rust of a value, and how it is held.
#[derive(Clone, Debug)]
pub struct Lowered {
    pub expr: Expr,
    pub rep: Rep,
}

impl Lowered {
    /// A value and how it is held.
    pub fn new(expr: Expr, rep: Rep) -> Self {
        Self { expr, rep }
    }

    /// Whether something is copied when the value has to be kept.
    pub fn is_copied(&self, ty: &Type) -> bool {
        match self.rep {
            Rep::Plain | Rep::New => false,
            Rep::Place | Rep::Ref | Rep::Inside => ty.foreign().is_none_or(|one| one.is_clone),
            Rep::Slice | Rep::MutRef => true,
        }
    }

    /// The value as one that can be kept. `ty` is its type.
    pub fn owned(self, ty: &Type) -> Expr {
        match (self.rep, ty) {
            (Rep::Plain | Rep::New, _) => self.expr,
            // What nobody can copy goes on as it is, or is only lent.
            (Rep::Place | Rep::Ref | Rep::Inside, ty)
                if ty.foreign().is_some_and(|one| !one.is_clone) =>
            {
                self.expr
            }

            (Rep::Place | Rep::Ref | Rep::MutRef, _) => self.expr.method("clone", vec![]),
            (Rep::Inside, ty) => match ty.bare() {
                Type::Str => match self.expr {
                    Expr::Method { on, args, .. } if is_as_str(&args) => {
                        on.method("cloned", vec![])
                    }
                    expr => expr.method("map", vec![Expr::name("str::to_owned")]),
                },
                Type::List(_) | Type::Bytes => {
                    self.expr.method("map", vec![Expr::name("<[_]>::to_vec")])
                }

                Type::Any(of, is_class) => {
                    let method = copy_name(&any_name(of, *is_class));
                    let copy = Expr::name("one").method(&method, vec![]);
                    let closure =
                        Expr::Closure { params: vec!["one".to_owned()], value: Box::new(copy) };
                    self.expr.method("map", vec![closure])
                }
                _ => self.expr.method("cloned", vec![]),
            },

            (Rep::Slice, Type::List(_) | Type::Bytes) => self.expr.method("to_vec", vec![]),
            (Rep::Slice, Type::Any(of, is_class)) => {
                self.expr.method(&copy_name(&any_name(of, *is_class)), vec![])
            }
            (Rep::Slice, _) => self.expr.to_text(),
        }
    }

    /// The value for a function that only looks at it.
    pub fn read(self) -> Expr {
        match self.rep {
            Rep::New | Rep::Place => self.expr.borrow(),
            Rep::Plain | Rep::Ref | Rep::Slice | Rep::MutRef | Rep::Inside => self.expr,
        }
    }

    /// A reference to the value, for a comparison.
    pub fn seen(self) -> Expr {
        match self.rep {
            Rep::MutRef => self.expr.deref().borrow(),
            _ => self.read(),
        }
    }
}

/// Whether something was only done to look at a text.
fn is_as_str(args: &[Expr]) -> bool {
    matches!(args, [Expr::Name(name)] if name == "String::as_str")
}

/// A text as `&str`.
pub fn text(value: Lowered) -> Expr {
    match value.rep {
        Rep::Slice => value.expr,
        _ => value.expr.method("as_str", vec![]),
    }
}
