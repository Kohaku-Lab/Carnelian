//! Lists made from another list.

use crate::check::checker::Checker;
use crate::check::values::collections::lists::item_of;
use crate::program::{Comprehension, Expr, ExprKind};
use crate::syntax::tree;
use crate::types::Type;

impl Checker {
    /// `[element for name in source if condition]`.
    pub fn comprehension(
        &mut self,
        one: &tree::Comprehension,
        wanted: Option<&Type>,
    ) -> (ExprKind, Type) {
        let source = self.value(&one.source);
        let ty = self.need_list(&source, "`for` goes through");

        // The name of each item is known only inside the brackets.
        let (item, (element, conditions)) =
            self.with_item(&one.name, ty, &source, |checker| checker.element(one, item_of(wanted)));

        let ty = Type::List(Box::new(element.ty.clone()));
        let made = Comprehension { element, item, source, conditions };
        (ExprKind::Comprehension(Box::new(made)), ty)
    }

    /// The element and the conditions.
    fn element(&mut self, one: &tree::Comprehension, wanted: Option<&Type>) -> (Expr, Vec<Expr>) {
        let conditions = one.conditions.iter().map(|condition| {
            self.expected(condition, &Type::Bool, |given| {
                format!("`if` needs True or False, and this is {given}")
            })
        });
        let conditions = conditions.collect();

        let element = self.value_as(&one.element, wanted);
        let item = wanted.cloned().unwrap_or_else(|| element.ty.clone());
        (self.item(element, &item), conditions)
    }
}
