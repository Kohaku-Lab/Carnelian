//! What `repr` gives, which a class can say itself.

use crate::check::checker::Checker;
use crate::program::{Ask, Expr};
use crate::types::Type;

impl Checker {
    /// The `repr` of a value, where its class says that.
    pub fn as_repr(&mut self, value: &Expr) -> Option<Expr> {
        let is_error = matches!(&value.ty, Type::Class(name, _) if name.is_error);
        if is_error {
            return None;
        }
        self.special(value, "__repr__", Vec::new(), value.span)
    }

    /// A value as it goes into a text, and whether its `repr` is still to be made there.
    pub(super) fn written(&mut self, value: Expr, repr: bool) -> (Expr, bool) {
        if !repr {
            let value = self.as_text(value);
            self.need_text(&value);
            return (value, false);
        }

        if let Some(said) = self.as_repr(&value) {
            return (said, false);
        }
        if value.ty != Type::None {
            self.need_repr(&value);
        }
        (value, true)
    }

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
