//! Things that leave their pointer to stand right inside of something else.

use std::cell::RefCell;
use std::rc::Rc;

use crate::own::root::Root;

/// A pointer whose thing can be put right inside of something else.
pub trait Given<T> {
    /// The thing itself, or a stop at `line` when somebody else has it, too. It is never copied.
    fn given(self, line: &str) -> T;
}

impl<T> Given<T> for Rc<RefCell<T>> {
    fn given(self, line: &str) -> T {
        alone(self, line).into_inner()
    }
}

impl<T> Given<T> for Rc<Root<T>> {
    fn given(self, line: &str) -> T {
        alone(self, line).into_inner()
    }
}

#[cfg(feature = "python")]
impl<T> Given<T> for crate::shared::python::Shared<T> {
    fn given(self, line: &str) -> T {
        crate::shared::python::Handle::try_into_inside(self).unwrap_or_else(|_| still(line))
    }
}

/// What a pointer points to, if it is the only one.
fn alone<P>(pointer: Rc<P>, line: &str) -> P {
    Rc::try_unwrap(pointer).unwrap_or_else(|_| still(line))
}

/// Stops because the thing has another name.
fn still(line: &str) -> ! {
    panic!("{line}: somebody else still has this, so it cannot stay here alone")
}
