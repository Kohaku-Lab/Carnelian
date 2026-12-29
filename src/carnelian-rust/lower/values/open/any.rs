//! Values whose type is chosen later or is any of several, and the object that `__init__` makes.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::Expr;
use crate::lower::names::field_name;
use crate::lower::types::owned;
use crate::lower::values::Rep;
use crate::program::{self, ExprKind};
use crate::types::Type;

impl Lowerer<'_> {
    /// A reference to the whole value for `T`, or to the part inside `Some` for `T | None`.
    pub fn opened(&mut self, value: &program::Expr, optional: bool) -> Expr {
        if self.has_open_text {
            self.is_shown(&value.ty);
        }

        if let (true, Type::Maybe(inner)) = (optional, &value.ty) {
            if matches!(value.kind, ExprKind::Nothing) {
                return Expr::Name(format!("None::<&{}>", owned(inner)));
            }

            let made = self.value(value);
            return match made.rep {
                Rep::Inside if inner.is_slice() => self.owned(value).method("as_ref", vec![]),
                Rep::Inside => made.expr,
                _ => made.expr.method("as_ref", vec![]),
            };
        }

        if matches!(value.kind, ExprKind::Nothing) {
            return self.typed_none(&value.ty).borrow();
        }

        let made = self.value(value);
        match made.rep {
            Rep::Slice | Rep::Inside => self.kept(made, value).borrow(),
            Rep::Plain => match made.expr {
                Expr::Deref(inner) => *inner,
                expr => expr.borrow(),
            },
            Rep::MutRef => made.seen(),
            _ => made.read(),
        }
    }

    /// `Box::new(value) as Box<dyn Shape>`.
    pub fn as_any(&mut self, value: &program::Expr, ty: &Type) -> Expr {
        let made = sized(self.owned(value));
        let value = match value.ty {
            Type::Any(..) => made,
            _ => Expr::call("Box::new", made),
        };
        Expr::As { value: Box::new(value), ty: owned(ty) }
    }

    /// A value that is any of several, where it is only looked at.
    pub fn read_any(&mut self, value: &program::Expr) -> Expr {
        if let ExprKind::AsAny(inner) = &value.kind {
            return match inner.ty.is_plain() {
                true => sized(self.plain(inner)).borrow(),
                false => self.read(inner),
            };
        }
        let made = self.value(value);
        match made.rep {
            _ if matches!(value.kind, ExprKind::Lend(_)) => made.expr,
            Rep::Slice => made.expr,
            _ => made.expr.method("as_ref", vec![]),
        }
    }

    /// The object that `__init__` makes of its fields.
    pub fn of_fields(&mut self, class: &str, args: &[program::Expr]) -> Expr {
        let is_error = self.errors.contains(class);
        let names = self.field_names.get(class).cloned().unwrap_or_default();
        let fields = names.iter().zip(args).map(|(field, arg)| {
            let is_boxed = self.field_is_boxed(class, field);
            (field_name(field, is_error), self.box_arg(arg, is_boxed))
        });
        Expr::Record { name: "Self".to_owned(), fields: fields.collect() }
    }
}

/// A number with the size that it has in the language, where nothing else says that.
pub fn sized(value: Expr) -> Expr {
    match value {
        Expr::Int(number) => Expr::Name(format!("{number}_i64")),
        value => value,
    }
}
