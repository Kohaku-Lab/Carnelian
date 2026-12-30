//! The pointer to an object of one thread.

/// One object that several names hold.
pub type Shared<T> = std::rc::Rc<std::cell::RefCell<T>>;
