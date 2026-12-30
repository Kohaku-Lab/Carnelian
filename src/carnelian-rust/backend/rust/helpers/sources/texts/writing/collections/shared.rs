//! What several names share as text.

impl<T: Repr> Repr for std::rc::Rc<std::cell::RefCell<T>> {
    fn write(&self, out: &mut String) {
        self.borrow().write(out);
    }
}
