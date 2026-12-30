//! Booleans as text.

impl Repr for bool {
    fn write(&self, out: &mut String) {
        *out += bool_text(*self);
    }
}
