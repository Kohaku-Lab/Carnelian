//! What is a text already.

/// What an object holds, written while it is looked at.
#[allow(dead_code)]
pub struct Written(pub String);

impl Repr for Written {
    fn write(&self, out: &mut String) {
        *out += &self.0;
    }
}
