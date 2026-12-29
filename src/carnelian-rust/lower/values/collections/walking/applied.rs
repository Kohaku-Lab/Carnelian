//! Lazy iterator adapters for map and filter.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::Expr;
use crate::lower::values::collections::walking::items::{By, Walk};
use crate::program::Comprehension;

impl Lowerer<'_> {
    /// An iterator applying the operation only when the next item is requested.
    pub(super) fn adapted(&mut self, one: &Comprehension, walk: &mut Walk) -> (String, Expr) {
        let mut used = one.element.vars();
        for test in &one.each.conditions {
            used.extend(test.vars());
        }
        let (param, source) = self.walk_chained(&one.each, &used, walk.changed);
        let element = self.owned(&one.element);

        let (method, body) = match one.each.conditions.first() {
            None => ("map", element),
            Some(test) => {
                let condition = Box::new(self.plain(test));
                let yes = Box::new(Expr::call("Some", element));
                let no = Box::new(Expr::name("None"));
                ("filter_map", Expr::Choose { condition, yes, no })
            }
        };
        let function = Expr::Closure { params: vec![param], value: Box::new(body) };
        (self.item(walk, By::Value), source.method(method, vec![function]))
    }
}
