//! Floats as text.

impl Repr for f64 {
    fn write(&self, out: &mut String) {
        *out += &float_text(*self);
    }
}
