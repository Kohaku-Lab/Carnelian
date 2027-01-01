//! The object that `__init__` makes.

use crate::check::checker::Checker;
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind};
use crate::syntax::tree;
use crate::types::Type;

/// A value of this type for a diagnostic, and `...` where somebody has to write one.
pub fn example(ty: &Type) -> &'static str {
    match ty {
        Type::Sized(size) if size.is_float() => "0.0",
        Type::Int | Type::Sized(_) => "0",
        Type::Float => "0.0",

        Type::Bool => "False",
        Type::Str => "\"\"",
        Type::Bytes => "b\"\"",
        Type::List(_) => "[]",
        Type::Dict(..) => "{}",
        Type::Set(_) => "set()",
        Type::Maybe(_) => "None",
        _ => "...",
    }
}

impl Checker {
    /// The object that `__init__` makes of its fields.
    pub fn new_object(
        &mut self,
        args: &[tree::Arg],
        call: &tree::Expr,
        needed: &str,
    ) -> (ExprKind, Type) {
        let ty = self.gives.clone();
        let class = ty.key().unwrap_or_default().to_owned();
        let fields = self.heads.get(&class).map_or(Vec::new(), |head| head.params.clone());

        let args = args.iter().zip(&fields).map(|(arg, field)| {
            let own = format!("self.{}", field.name);
            if self.meaning(&own).is_some() {
                let value = self.for_field(&arg.value, &field.ty);
                self.names.remove(&own);
                return value;
            }

            let message = match needed {
                "" => format!("`{}` does not always get a value", field.name),
                "self" => format!("`self` needs every field, but `{own}` has no value yet"),
                "return" => format!("`__init__` cannot return before `{own}` has a value"),
                method => {
                    format!("`{method}` can see the whole object, but `{own}` has no value yet")
                }
            };

            let initial = if needed.is_empty() { "..." } else { example(&field.ty) };
            self.wrong_type(
                call.span,
                message,
                "give it a value first",
                format!("{own} = {initial}"),
            );
            self.broken_at(call.span)
        });
        (ExprKind::Fields { class, args: args.collect() }, ty)
    }

    /// The value for a field in `__init__`.
    pub fn for_field(&mut self, value: &tree::Expr, ty: &Type) -> Expr {
        let value = self.value_as(value, Some(ty));
        let value = self.fit(value, ty);
        if !ty.takes(&value.ty) {
            let message = format!("this field is {ty}, and this is {}", value.ty);
            self.wrong(Kind::Type, value.span, message);
        }
        value
    }
}
