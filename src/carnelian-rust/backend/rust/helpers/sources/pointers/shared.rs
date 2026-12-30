//! A new object of one thread.

/// Makes an object that several names can hold.
pub fn shared<T>(value: T) -> Shared<T> {
    std::rc::Rc::new(std::cell::RefCell::new(value))
}
