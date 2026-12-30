//! What a shared collection shows to a generic function.

impl<T> Shown for std::rc::Rc<std::cell::RefCell<T>> where Self: Repr {}
