//! 32-bit floats as text.

impl Repr for f32 {
    fn write(&self, out: &mut String) {
        *out += &float_text(f64::from(*self));
    }
}
