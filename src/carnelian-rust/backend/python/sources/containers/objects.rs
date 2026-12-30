//! Container identities that are visible more than once in a single Python call.

use std::any::Any;
use std::collections::HashMap;

/// The Rust representations of one Python object, held for the duration of the call.
struct Input {
    object: Py<PyAny>,
    values: Vec<Box<dyn Any>>,
    mutable: bool,
    view: bool,
}

/// The objects of one invocation, including its mutable arguments and result.
#[derive(Default)]
pub struct Objects {
    inputs: HashMap<usize, Input>,
    outputs: HashMap<usize, Py<PyAny>>,
    repeated: bool,
}

impl Objects {
    /// Whether the same container was given to more than one place.
    pub fn repeated(&self) -> bool {
        self.repeated
    }

    /// Whether this is the first writeback to this Python container.
    pub fn first(&mut self, object: &Bound<'_, PyAny>) -> bool {
        self.inputs.remove(&(object.as_ptr() as usize)).is_some()
    }

    /// The handle already made for this argument, or the one made by reading its contents.
    pub fn read<T: 'static>(
        &mut self,
        given: &Bound<'_, PyAny>,
        mutable: bool,
        view: bool,
        make: impl FnOnce(&mut Self) -> PyResult<T>,
    ) -> PyResult<Shared<T>> {
        let id = given.as_ptr() as usize;
        if let Some(input) = self.inputs.get_mut(&id) {
            self.repeated = true;
            if input.values.is_empty() {
                return Err(pyo3::exceptions::PyTypeError::new_err("a container holds itself"));
            }

            let found = input.values.iter().find_map(|v| v.downcast_ref::<Shared<T>>());
            if mutable && (found.is_none() || input.values.len() > 1) || input.mutable && found.is_none() {
                return Err(pyo3::exceptions::PyTypeError::new_err(
                    "the same container cannot have two types when one argument changes it",
                ));
            }

            if (input.view || view) && (input.mutable || mutable) {
                return Err(pyo3::exceptions::PyValueError::new_err(
                    "a view cannot share a container with an argument that changes it",
                ));
            }

            if let Some(value) = found {
                input.mutable |= mutable;
                input.view |= view;
                if mutable {
                    self.outputs.insert(place(value), input.object.clone_ref(given.py()));
                }
                return Ok(value.clone());
            }
        }

        let mut input = self.inputs.insert(id, Input {
            object: given.clone().unbind(), values: Vec::new(), mutable, view,
        });
        let value = held(make(self)?);

        let row = self.inputs.get_mut(&id).expect("the argument is still being read");
        if let Some(old) = input.take() {
            row.values = old.values;
        }
        row.values.push(Box::new(value.clone()));
        if mutable {
            self.outputs.insert(place(&value), row.object.clone_ref(given.py()));
        }
        Ok(value)
    }

    /// The same Python container at each occurrence of one handle in the result.
    pub fn write<T>(
        &mut self,
        py: Python<'_>,
        value: &Shared<T>,
        make: impl FnOnce(&mut Self) -> PyResult<Py<PyAny>>,
    ) -> PyResult<Py<PyAny>> {
        let id = place(value);
        if let Some(previous) = self.outputs.get(&id) {
            return Ok(previous.clone_ref(py));
        }

        let result = make(self)?;
        self.outputs.insert(id, result.clone_ref(py));
        Ok(result)
    }
}
