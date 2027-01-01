//! What `repr` gives of an error.

use crate::check::checker::Checker;
use crate::program::{Ask, Expr};
use crate::types::Type;

impl Checker {
    /// Checks that a value has a `repr`, and notes which error a line asks for it.
    pub fn need_repr(&mut self, value: &Expr) {
        match &value.ty {
            Type::Class(name, _) if name.is_error => {
                let line = self.own_source.place(value.span.start).line;
                let asked = (name.path.clone(), Ask::Shown);
                self.kinds.asked.wanted.entry(asked).or_insert(line);
            }
            _ => self.need_text(value),
        }
    }

    /// Whether what an error holds can be written in its `repr`. Other errors there have one, too.
    pub fn has_repr(&self, ty: &Type) -> bool {
        self.shows(ty, true, &mut Vec::new())
    }
}
