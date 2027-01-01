//! JSON trees, without a detour through text.

use {DATA} as Document;
use pyo3::exceptions::{PyTypeError as BadKind, PyValueError as BadValue};
use pyo3::types as json_types;

/// The maximum nesting of JSON containers at the Python boundary.
const JSON_DEPTH: usize = 64;

/// The supported numeric range excludes NaNs and infinities.
fn finite(number: f64) -> PyResult<f64> {
    if number.is_finite() {
        Ok(number)
    } else {
        Err(BadValue::new_err("JSON numbers must be finite"))
    }
}

/// The active path and completed containers with their heights, for one JSON value.
struct JsonTree<T> {
    parents: Vec<(usize, usize)>,
    finished: std::collections::HashMap<usize, (T, usize)>,
}

impl<T> JsonTree<T> {
    /// An empty traversal, independent of every other conversion.
    fn new() -> Self {
        Self { parents: Vec::new(), finished: std::collections::HashMap::new() }
    }

    /// Returns a complete container or starts a new one on this path.
    fn enter(&mut self, id: usize) -> PyResult<Option<&T>> {
        let cached = self.finished.get(&id);
        let height = cached.map_or(1, |(_, height)| *height);
        if self.parents.len() + height > JSON_DEPTH {
            return Err(BadValue::new_err("JSON is nested too deeply"));
        }

        if let Some((value, _)) = cached {
            if let Some((_, parent)) = self.parents.last_mut() {
                *parent = (*parent).max(1 + height);
            }
            return Ok(Some(value));
        }
        if self.parents.iter().any(|(here, _)| *here == id) {
            return Err(BadValue::new_err("a JSON list or dict contains itself"));
        }
        self.parents.push((id, 1));
        Ok(None)
    }

    /// Records a complete container and extends the height of its parent.
    fn finish(&mut self, value: T) {
        let (id, height) = self.parents.pop().expect("a JSON container was entered");
        self.finished.insert(id, (value, height));
        if let Some((_, parent)) = self.parents.last_mut() {
            *parent = (*parent).max(1 + height);
        }
    }
}

impl FromPython for Document {
    fn from_python(given: &Bound<'_, PyAny>) -> PyResult<Self> {
        read_json(given, &mut JsonTree::new())
    }
}

/// A JSON value, with the identities of its enclosing containers.
fn read_json(given: &Bound<'_, PyAny>, input: &mut JsonTree<Document>) -> PyResult<Document> {
    if given.is_none() {
        return Ok(Document::Null);
    }
    if given.is_exact_instance_of::<json_types::PyBool>() {
        return Ok(Document::Bool { value: given.extract()? });
    }
    if given.is_exact_instance_of::<json_types::PyInt>() {
        return Ok(Document::Int { value: given.extract()? });
    }

    if given.is_exact_instance_of::<json_types::PyFloat>() {
        return Ok(Document::Float { value: finite(given.extract()?)? });
    }
    if given.is_exact_instance_of::<json_types::PyString>() {
        return Ok(Document::Text { value: given.extract()? });
    }

    if let Some(done) = input.enter(given.as_ptr() as usize)? {
        return Ok(done.clone());
    }
    let result = read_container(given, input)?;
    input.finish(result.clone());
    Ok(result)
}

/// A list or an object with string keys.
fn read_container(given: &Bound<'_, PyAny>, input: &mut JsonTree<Document>) -> PyResult<Document> {
    if let Ok(list) = given.cast_exact::<json_types::PyList>() {
        let mut items = Vec::new();
        for item in list.iter() {
            items.push(read_json(&item, input)?);
        }
        return Ok(Document::List { items: shared(items) });
    }

    if let Ok(dict) = given.cast_exact::<json_types::PyDict>() {
        let mut fields = carnelian_std::Dict::new();
        for (key, item) in dict.iter() {
            if !key.is_exact_instance_of::<json_types::PyString>() {
                return Err(BadKind::new_err("JSON object keys must be strings"));
            }
            fields.insert(key.extract::<String>()?, read_json(&item, input)?);
        }
        return Ok(Document::Object { fields: shared(fields) });
    }
    Err(BadKind::new_err("expected a JSON value"))
}

impl ToPython for Document {
    fn to_python(&self, py: Python<'_>, _: Owns) -> PyResult<Py<PyAny>> {
        write_json(self, py, &mut JsonOutput::new())
    }
}

/// The Python containers made for this value.
type JsonOutput = JsonTree<Py<PyAny>>;

/// A native Python tree with bounded recursion even for a cyclic Carnelian value.
fn write_json(value: &Document, py: Python<'_>, done: &mut JsonOutput) -> PyResult<Py<PyAny>> {
    let id = match value {
        Document::List { items } => &*items.borrow() as *const _ as usize,
        Document::Object { fields } => &*fields.borrow() as *const _ as usize,
        _ => return write_part(value, py, done),
    };
    if let Some(found) = done.enter(id)? {
        return Ok(found.clone_ref(py));
    }

    let result = write_part(value, py, done)?;
    done.finish(result.clone_ref(py));
    Ok(result)
}

/// One previously unseen value, with its children.
fn write_part(value: &Document, py: Python<'_>, done: &mut JsonOutput) -> PyResult<Py<PyAny>> {
    match value {
        Document::Null => Ok(py.None()),
        Document::Bool { value } => value.into_py_any(py),
        Document::Int { value } => value.into_py_any(py),
        Document::Float { value } => finite(*value)?.into_py_any(py),
        Document::Text { value } => value.into_py_any(py),

        Document::List { items } => {
            let list = json_types::PyList::empty(py);
            for item in items.borrow().iter() {
                list.append(write_json(item, py, done)?)?;
            }
            Ok(list.into_any().unbind())
        }

        Document::Object { fields } => {
            let dict = json_types::PyDict::new(py);
            for (key, field) in &*fields.borrow() {
                dict.set_item(key, write_json(field, py, done)?)?;
            }
            Ok(dict.into_any().unbind())
        }
    }
}
