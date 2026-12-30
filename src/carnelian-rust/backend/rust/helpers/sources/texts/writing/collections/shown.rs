//! What a shared collection shows to a generic function.

impl<T: Repr> Shown for std::rc::Rc<std::cell::RefCell<T>> {}
