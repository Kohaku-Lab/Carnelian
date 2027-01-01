//! How Python makes an exception of the program by itself.

/// The exception for an error that is there already, which is not made from its fields.
pub fn thrown(kind: &Bound<'_, pyo3::types::PyType>, text: String) -> PyErr {
    match kind.call_method1("__new__", (kind, text)) {
        Ok(one) => PyErr::from_value(one),
        Err(why) => why,
    }
}

/// Lets Python make exceptions of this class by what `make` takes, behind the new one. One that is copied or comes
/// from `pickle` has its text already.
pub fn makes(class: &Bound<'_, pyo3::types::PyType>, make: Bound<'_, PyAny>) -> PyResult<()> {
    let py = class.py();
    let init = c"lambda make: lambda self, /, *args, **named: make(self, *args, **named)";
    let init = py.eval(init, None, None)?.call1((make,))?;
    init.setattr("__name__", "__init__")?;
    init.setattr("__qualname__", format!("{}.__init__", class.name()?))?;
    class.setattr("__init__", init)?;

    let back = c"lambda new: lambda self: (new, (type(self), *self.args), self.__dict__)";
    let new = py.import("copyreg")?.getattr("__newobj__")?;
    class.setattr("__reduce__", py.eval(back, None, None)?.call1((new,))?)
}
