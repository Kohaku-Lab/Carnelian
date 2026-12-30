//! Boxed recursive values as text.

impl<T: Repr> Repr for Box<T> {
    fn write(&self, out: &mut String) {
        (**self).write(out);
    }
}
