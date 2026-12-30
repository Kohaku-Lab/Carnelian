//! Python collections own their contents but can hold shared objects.

/// A collection shared by the names that refer to it.
pub type Shared<T> = std::rc::Rc<RefCell<T>>;

/// The address of a collection retained by this call.
fn place<T>(value: &Shared<T>) -> usize {
    std::rc::Rc::as_ptr(value) as usize
}

#[allow(unused_imports)]
pub use self::held as shared;

/// A collection that lives behind a handle only during a call without the GIL.
pub fn held<T>(value: T) -> std::rc::Rc<RefCell<T>> {
    std::rc::Rc::new(RefCell::new(value))
}

/// The contents of a returned collection, independent of any other handles.
pub fn contents<T: Clone>(value: std::rc::Rc<RefCell<T>>) -> T {
    std::rc::Rc::unwrap_or_clone(value).into_inner()
}

/// Keeps the changes to a collection even when the call raises an error.
pub fn editing<T: Default + Clone, R>(
    value: &mut T,
    run: impl FnOnce(&std::rc::Rc<RefCell<T>>) -> R,
) -> R {
    let handle = held(std::mem::take(value));
    let result = catch_unwind(AssertUnwindSafe(|| run(&handle)));
    *value = contents(handle);
    match result {
        Ok(result) => result,
        Err(why) => std::panic::resume_unwind(why),
    }
}

impl<T: FromPython> FromPython for std::rc::Rc<RefCell<T>> {
    fn from_python(given: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(held(T::from_python(given)?))
    }
}

impl<T: ToPython> ToPython for std::rc::Rc<RefCell<T>> {
    fn to_python(&self, py: Python<'_>, owns: Owns) -> PyResult<Py<PyAny>> {
        self.borrow().to_python(py, owns)
    }
}
