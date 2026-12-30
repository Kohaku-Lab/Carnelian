//! What several names share as text, where things stand right in it.

impl<T: Repr> Repr for own::Shared<T> {
    fn write(&self, out: &mut String) {
        use carnelian_std::own::At as _;
        self.borrow().write(out);
    }
}
