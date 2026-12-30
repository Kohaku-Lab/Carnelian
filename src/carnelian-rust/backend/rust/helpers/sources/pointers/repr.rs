//! What several names share as text.

impl<T: Repr> Repr for Shared<T> {
    fn write(&self, out: &mut String) {
        self.borrow().write(out);
    }
}
