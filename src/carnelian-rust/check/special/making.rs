//! The object that `__init__` makes.

use crate::check::checker::Checker;
use crate::check::values::fitted;
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind};
use crate::syntax::tree;
use crate::types::Type;

impl Checker {
    /// The object that `__init__` makes of its fields.
    pub fn new_object(&mut self, args: &[tree::Arg], call: &tree::Expr) -> (ExprKind, Type) {
        let ty = self.gives.clone();
        let class = ty.key().unwrap_or_default().to_owned();
        let fields = self.heads.get(&class).map_or(Vec::new(), |head| head.params.clone());

        let args = args.iter().zip(&fields).map(|(arg, field)| {
            let own = format!("self.{}", field.name);
            if self.meaning(&own).is_some() {
                return self.for_field(&arg.value, &field.ty);
            }

            let message = format!("`{}` does not always get a value", field.name);
            self.wrong_type(call.span, message, "give it one on every way", format!("{own} = ..."));
            self.broken_at(call.span)
        });
        (ExprKind::Fields { class, args: args.collect() }, ty)
    }

    /// The value for a field in `__init__`.
    pub fn for_field(&mut self, value: &tree::Expr, ty: &Type) -> Expr {
        let value = self.value_as(value, Some(ty));
        let value = fitted(self.as_any(value, ty), ty);
        if !ty.takes(&value.ty) {
            let message = format!("this field is {ty}, and this is {}", value.ty);
            self.wrong(Kind::Type, value.span, message);
        }
        value
    }
}
