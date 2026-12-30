//! Recursive optional fields boxed as `Option<Box<T>>` to break size cycles.

use crate::check::checker::{Checker, Head};
use crate::diagnostics::{Diagnostic, Kind};
use crate::program::Param;
use crate::source::Span;
use crate::syntax::tree;
use crate::types::Type;

impl Checker {
    /// Marks optional fields that break a recursive type cycle (or inherit a boxed parent field).
    pub fn mark_boxed_fields(&mut self, module: &tree::Module, heads: &mut [Option<Head>]) {
        for (item, head) in module.items.iter().zip(heads.iter_mut()) {
            let (tree::Item::Class(class), Some(head)) = (item, head.as_mut()) else { continue };
            let name = &class.name.text;
            for field in &mut head.params {
                let is_cycle = matches!(field.ty, Type::Maybe(_))
                    && self.needs(&field.ty, name, &mut vec![name.clone()]);
                if is_cycle {
                    field.boxed = true;
                }
            }

            if let Some(stored) = self.heads.get_mut(name) {
                stored.params = head.params.clone();
            }
        }

        // Propagate boxing down inheritance so `Any<Parent>` field signatures stay identical.
        for (item, head) in module.items.iter().zip(heads.iter_mut()) {
            let (tree::Item::Class(class), Some(head)) = (item, head.as_mut()) else { continue };
            let name = &class.name.text;
            let mut changed = false;

            for field in &mut head.params {
                if !field.boxed && self.parent_field_boxed(name, &field.name) {
                    field.boxed = true;
                    changed = true;
                }
            }
            if changed {
                if let Some(stored) = self.heads.get_mut(name) {
                    stored.params = head.params.clone();
                }
            }
        }
    }

    /// Refuses a class of which nobody can make the first object, or whose values have no end.
    pub fn check_self_cycle(&mut self, name: &str, fields: &[Param], is_error: bool, span: Span) {
        let bad_cycle = fields.iter().any(|field| {
            let (ty, mut seen) = (&field.ty, Vec::new());
            let has_none = match self.by_steps {
                true => self.needs_first(ty, name, &mut seen),
                false => self.needs_direct(ty, name, &mut seen),
            };

            let is_boxed = field.boxed && !self.by_steps;
            has_none || (!is_boxed && self.needs(ty, name, &mut seen))
        });

        if bad_cycle {
            let message = format!("a `{name}` would hold a `{name}`, and that one another");
            let mut wrong = Diagnostic::new(Kind::Type, span, message);
            if !(self.by_steps && is_error) {
                wrong = wrong.or("make it optional", format!("{name} | None"));
            }
            self.found.push(wrong.or("hold any number of them", format!("list[{name}]")));
        }
    }

    /// Whether any ancestor class of `class` stores `field` as `Option<Box<T>>`.
    fn parent_field_boxed(&self, class: &str, field: &str) -> bool {
        let mut parent = self.parents.get(class).map(String::as_str);
        while let Some(above) = parent {
            if let Some(head) = self.heads.get(above) {
                if head.params.iter().any(|one| one.name == field && one.boxed) {
                    return true;
                }
            }
            parent = self.parents.get(above).map(String::as_str);
        }
        false
    }
}
