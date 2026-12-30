//! Lists and objects as text.

/// A value as it is written in a program.
pub fn repr<T: Repr + ?Sized>(value: &T) -> String {
    let mut out = String::new();
    value.write(&mut out);
    out
}

/// What can be written as in a program.
pub trait Repr {
    /// Adds the value to a text.
    fn write(&self, out: &mut String);
}

impl<T: Repr + ?Sized> Repr for &T {
    fn write(&self, out: &mut String) {
        (**self).write(out);
    }
}
