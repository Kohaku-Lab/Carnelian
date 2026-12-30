//! Which object it is.

/// Gives the place of an object, which no other one has meanwhile.
pub fn place<T>(one: &Shared<T>) -> *const () {
    std::rc::Rc::as_ptr(one).cast()
}
