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

/// Ancestors detect cycles; finished subtrees can occur on more than one path.
#[derive(Default)]
struct JsonInput {
    parents: Vec<usize>,
    finished: std::collections::HashMap<(usize, usize), Document>,
}

impl FromPython for Document {
    fn from_python(given: &Bound<'_, PyAny>) -> PyResult<Self> {
        read_json(given, &mut JsonInput::default())
    }
}

/// A JSON value, with the identities of its enclosing containers.
fn read_json(given: &Bound<'_, PyAny>, input: &mut JsonInput) -> PyResult<Document> {
    if given.is_none() {
        return Ok(Document::Null);
    }
    if given.is_instance_of::<json_types::PyBool>() {
        return Ok(Document::Bool { value: given.extract()? });
    }
    if given.is_instance_of::<json_types::PyInt>() {
        return Ok(Document::Int { value: given.extract()? });
    }

    if given.is_instance_of::<json_types::PyFloat>() {
        return Ok(Document::Float { value: finite(given.extract()?)? });
    }
    if given.is_instance_of::<json_types::PyString>() {
        return Ok(Document::Text { value: given.extract()? });
    }

    let here = given.as_ptr() as usize;
    if input.parents.contains(&here) {
        return Err(BadValue::new_err("a JSON list or dict contains itself"));
    }
    if input.parents.len() >= JSON_DEPTH {
        return Err(BadValue::new_err("JSON is nested too deeply"));
    }

    let key = (here, input.parents.len());
    if let Some(done) = input.finished.get(&key) {
        return Ok(done.clone());
    }
    input.parents.push(here);
    let result = read_container(given, input)?;
    input.parents.pop();
    input.finished.insert(key, result.clone());
    Ok(result)
}

/// A list or an object with string keys.
fn read_container(given: &Bound<'_, PyAny>, input: &mut JsonInput) -> PyResult<Document> {
    if let Ok(list) = given.cast::<json_types::PyList>() {
        let mut items = Vec::new();
        for item in list.iter() {
            items.push(read_json(&item, input)?);
        }
        return Ok(Document::List { items: shared(items) });
    }

    if let Ok(dict) = given.cast::<json_types::PyDict>() {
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
        write_json(self, py, 0, &mut JsonOutput::new())
    }
}

/// The finished Python containers at each depth.
type JsonOutput = std::collections::HashMap<(usize, usize), Py<PyAny>>;

/// A native Python tree with bounded recursion even for a cyclic Carnelian value.
fn write_json(value: &Document, py: Python<'_>, depth: usize, done: &mut JsonOutput) -> PyResult<Py<PyAny>> {
    let id = match value {
        Document::List { items } => &*items.borrow() as *const _ as usize,
        Document::Object { fields } => &*fields.borrow() as *const _ as usize,
        _ => return write_part(value, py, depth, done),
    };
    if let Some(found) = done.get(&(id, depth)) {
        return Ok(found.clone_ref(py));
    }

    let result = write_part(value, py, depth, done)?;
    done.insert((id, depth), result.clone_ref(py));
    Ok(result)
}

/// One previously unseen value, with its children.
fn write_part(value: &Document, py: Python<'_>, depth: usize, done: &mut JsonOutput) -> PyResult<Py<PyAny>> {
    match value {
        Document::Null => Ok(py.None()),
        Document::Bool { value } => value.into_py_any(py),
        Document::Int { value } => value.into_py_any(py),
        Document::Float { value } => finite(*value)?.into_py_any(py),
        Document::Text { value } => value.into_py_any(py),
        _ if depth >= JSON_DEPTH => Err(BadValue::new_err("JSON is nested too deeply")),

        Document::List { items } => {
            let list = json_types::PyList::empty(py);
            for item in items.borrow().iter() {
                list.append(write_json(item, py, depth + 1, done)?)?;
            }
            Ok(list.into_any().unbind())
        }

        Document::Object { fields } => {
            let dict = json_types::PyDict::new(py);
            for (key, field) in &*fields.borrow() {
                dict.set_item(key, write_json(field, py, depth + 1, done)?)?;
            }
            Ok(dict.into_any().unbind())
        }
    }
}
