//! An object of a class that others are a kind of. Python has only the class itself.

let Some(value) = &carnelian_std::own::kin::of::<{EXACT}>(value) else {
    let name = carnelian_std::own::kin::name(value);
    let message = format!("cannot pickle {name}, which stands where a {PYTHON} does");
    return Err(pyo3::exceptions::PyTypeError::new_err(message));
};
