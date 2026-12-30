//! Integers as text.

impl Repr for i64 {
    fn write(&self, out: &mut String) {
        *out += &self.to_string();
    }
}
