//! Shifting spans inside a copied foreign class so every span remains distinct and ordered.

use crate::source::Span;
use crate::syntax::tree::{visit_class, Class, VisitMut};

/// Shifts every span in a copied foreign class by `offset`.
pub fn shift_class(class: &mut Class, offset: usize) {
    /// Adds a fixed byte offset to every span in a tree.
    struct Shifter(usize);

    impl VisitMut for Shifter {
        fn span(&mut self, span: &mut Span) {
            span.start += self.0;
            span.end += self.0;
        }
    }

    let mut shifter = Shifter(offset);
    visit_class(class, &mut shifter);
}
