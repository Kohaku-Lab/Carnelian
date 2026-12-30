//! Python collections own their contents but can hold shared objects.

impl<T: FromPython> FromPython for std::rc::Rc<RefCell<T>> {
    fn from_python(given: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(std::rc::Rc::new(RefCell::new(T::from_python(given)?)))
    }
}

impl<T: ToPython> ToPython for std::rc::Rc<RefCell<T>> {
    fn to_python(&self, py: Python<'_>, owns: Owns) -> PyResult<Py<PyAny>> {
        self.borrow().to_python(py, owns)
    }
}
