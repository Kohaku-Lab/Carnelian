//! Native one-dimensional numerical buffers held for one attached call.

pub(crate) mod arrays {
    use pyo3::buffer::PyUntypedBuffer;
    use pyo3::exceptions::{PyTypeError, PyValueError};
    use pyo3::prelude::*;
    use std::any::TypeId;
    use std::mem::{align_of, size_of};
    use std::ops::Range;

    /// A default expression or a supplied object, including an explicit Python None.
    pub(in super::super) enum Arg<'py, T> {
        Default(T),
        Given(Bound<'py, PyAny>),
    }

    impl<'a, 'py, T> FromPyObject<'a, 'py> for Arg<'py, T> {
        type Error = PyErr;

        fn extract(value: Borrowed<'a, 'py, PyAny>) -> PyResult<Self> {
            Ok(Self::Given(value.to_owned()))
        }
    }

    /// A sequence passed to an entry that cannot use a native array.
    pub fn list_only(value: &Bound<'_, PyAny>, why: &'static str) -> PyResult<()> {
        if value.is_instance_of::<pyo3::types::PyList>() { return Ok(()); }
        match pyo3::types::PyMemoryView::from(value) {
            Ok(_) => Err(PyTypeError::new_err(why)),
            Err(e) if e.is_instance_of::<PyTypeError>(value.py()) => Ok(()),
            Err(e) => Err(e),
        }
    }

    /// The byte ranges already supplied to this call, including read-only arguments.
    #[derive(Default)]
    pub(in super::super) struct Inputs(Vec<(Range<usize>, bool, &'static str)>);

    /// One pinned export. The type and permissions are fixed before any slices exist.
    pub(in super::super) struct Array<T> {
        _export: PyUntypedBuffer,
        start: *mut T,
        len: usize,
        writable: bool,
    }

    /// Only native-endian scalar PEP 3118 formats of the exact width and signedness.
    fn accepts<T: 'static>(format: &[u8]) -> bool {
        let (native, code) = match format {
            [b'@', c] | [c] => (true, *c),
            [b'=', c] => (false, *c),
            [b'<', c] if cfg!(target_endian = "little") => (false, *c),
            [b'>' | b'!', c] if cfg!(target_endian = "big") => (false, *c),
            _ => return false,
        };

        let ty = TypeId::of::<T>();
        match code {
            b'd' => ty == TypeId::of::<f64>(),
            b'f' => ty == TypeId::of::<f32>(),
            b'b' => ty == TypeId::of::<i8>(),
            b'B' => ty == TypeId::of::<u8>(),
            b'h' => ty == TypeId::of::<i16>(),
            b'H' => ty == TypeId::of::<u16>(),
            b'i' => ty == TypeId::of::<i32>(),
            b'I' => ty == TypeId::of::<u32>(),

            b'q' => ty == TypeId::of::<i64>(),
            b'Q' => ty == TypeId::of::<u64>(),
            b'l' if native && size_of::<std::ffi::c_long>() == 8 => ty == TypeId::of::<i64>(),
            b'L' if native && size_of::<std::ffi::c_long>() == 8 => ty == TypeId::of::<u64>(),
            b'l' => ty == TypeId::of::<i32>(),
            b'L' => ty == TypeId::of::<u32>(),
            b'N' if native => ty == TypeId::of::<usize>(),
            _ => false,
        }
    }

    impl Inputs {
        /// Checks an export and reserves its nonempty byte range before any loan starts.
        pub fn get<T: 'static>(&mut self, value: &Bound<'_, PyAny>, name: &'static str,
            writable: bool) -> PyResult<Option<Array<T>>> {
            if value.is_instance_of::<pyo3::types::PyList>() { return Ok(None); }
            let view = match pyo3::types::PyMemoryView::from(value) {
                Ok(view) => view,
                Err(e) if e.is_instance_of::<PyTypeError>(value.py())
                    && value.is_instance_of::<pyo3::types::PySequence>() => return Ok(None),
                Err(e) => return Err(e),
            };

            // CPython includes the build mode in Py_GetVersion, independent of sys attributes.
            if Python::version_str().contains("free-thread") {
                return Err(PyTypeError::new_err("borrowing an array requires the GIL; pass a list"));
            }

            let buf = PyUntypedBuffer::get(view.as_any())?;
            if buf.item_size() != size_of::<T>() || !accepts::<T>(buf.format().to_bytes()) {
                let ty = std::any::type_name::<T>();
                return Err(PyTypeError::new_err(format!("{name} needs native {ty} elements; use astype to convert the dtype")));
            }
            if buf.dimensions() != 1 || buf.suboffsets().is_some() || !buf.is_c_contiguous()
                || buf.strides()[0] < 0 || buf.shape()[0].checked_mul(size_of::<T>()) != Some(buf.len_bytes()) {
                return Err(PyValueError::new_err(format!("{name} needs a one-dimensional C-contiguous array; use np.ascontiguousarray")));
            }

            if writable && buf.readonly() {
                return Err(PyValueError::new_err(format!("{name} needs a writable array")));
            }

            let len = buf.shape()[0];
            let start = buf.buf_ptr().cast::<T>();
            if len != 0 {
                if start.is_null() || start.addr() % align_of::<T>() != 0 {
                    return Err(PyValueError::new_err(format!("{name} needs aligned storage; use a copy")));
                }
                self.reserve(start.addr(), buf.len_bytes(), writable, name)?;
            }
            Ok(Some(Array { _export: buf, start, len, writable }))
        }

        /// Two reads may overlap. A write is exclusive even across different dtypes.
        fn reserve(&mut self, start: usize, bytes: usize, write: bool, name: &'static str) -> PyResult<()> {
            let end = start.checked_add(bytes).filter(|_| bytes <= isize::MAX as usize)
                .ok_or_else(|| PyValueError::new_err(format!("{name} is too large")))?;
            for (other, writes, label) in &self.0 {
                if (write || *writes) && start < other.end && other.start < end {
                    return Err(PyValueError::new_err(format!("{name} and {label} overlap; pass separate arrays")));
                }
            }
            self.0.push((start..end, write, name));
            Ok(())
        }
    }

    /// An ordinary list read alongside an argument that may update that same list.
    pub enum Live<'a, T> {
        List(&'a super::Shared<Vec<T>>),
        Array(&'a [T]),
    }

    /// One access to the current contents.
    pub enum Contents<'a, T> {
        List(carnelian_std::shared::python::Reading<'a, Vec<T>>),
        Array(&'a [T]),
    }

    impl<T> Live<'_, T> {
        /// The list at this use, or a slice already borrowed for the whole call.
        pub fn borrow(&self) -> Contents<'_, T> {
            match self {
                Self::List(xs) => Contents::List(xs.borrow()),
                Self::Array(xs) => Contents::Array(xs),
            }
        }
    }

    impl<T> std::ops::Deref for Contents<'_, T> {
        type Target = [T];

        /// Current list contents or the loaned slice.
        fn deref(&self) -> &[T] {
            match self { Self::List(xs) => xs, Self::Array(xs) => xs }
        }
    }

    /// The two permissions of an exported array.
    enum Slice<'a, T> {
        Read(&'a [T]),
        Write(&'a mut [T]),
    }

    impl<T> Array<T> {
        /// Borrows this export once for the duration of the attached Rust expression.
        fn slice(&mut self) -> Slice<'_, T> {
            if self.len == 0 {
                return if self.writable { Slice::Write(&mut []) } else { Slice::Read(&[]) };
            }

            // SAFETY: Inputs checked native primitive format, alignment, length, write
            // permission and all conflicting byte ranges. The live export pins one
            // contiguous allocation. No Python call, detach or export release occurs
            // while borrowed. The caller must exclude concurrent writers and, for
            // writable inputs, readers too, including through other mappings.
            unsafe {
                if self.writable {
                    Slice::Write(std::slice::from_raw_parts_mut(self.start, self.len))
                } else {
                    Slice::Read(std::slice::from_raw_parts(self.start, self.len))
                }
            }
        }

        /// The contents of a read-only argument.
        pub fn read(&mut self) -> &[T] {
            match self.slice() { Slice::Read(xs) => xs, Slice::Write(xs) => xs }
        }

        /// The contents of a mutable view.
        pub fn write(&mut self) -> &mut [T] {
            match self.slice() { Slice::Write(xs) => xs, Slice::Read(_) => unreachable!() }
        }
    }
}
