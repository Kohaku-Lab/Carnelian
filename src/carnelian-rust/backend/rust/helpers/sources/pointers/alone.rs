//! The end of an object.

/// Gives what an object holds, if this is its only name.
pub fn alone<T>(one: Shared<T>) -> Option<T> {
    std::rc::Rc::into_inner(one).map(std::cell::RefCell::into_inner)
}
