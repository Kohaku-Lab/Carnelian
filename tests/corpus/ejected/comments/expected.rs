// The first line of all.
//! Prices of a shop.

// What can be bought.
// It has a name.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    // Without the tax.
    pub price: f64,
    // how many there are
    pub count: i64,
}

pub type ItemRef = crn::Ref<Item>;

impl Item {
    pub fn new(price: f64, count: i64) -> Self {
        Self { price, count }
    }
}

impl ItemRef {
    pub fn new(price: f64, count: i64) -> Self {
        Item::new(price, count).into()
    }

    // All of them together.
    pub fn value(&self) -> f64 {
        // A comment above a line.
        self.borrow().price * (self.borrow().count as f64)
    }
}

#[derive(Clone, Debug)]
pub struct NoPrice {
    // What it was asked for.
    pub name: String,
}

impl NoPrice {
    pub fn new(name: String) -> Self {
        Self { name }
    }
}

impl std::fmt::Display for NoPrice {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "NoPrice(name={})", crn::repr(&self.name))
    }
}

impl std::error::Error for NoPrice {}

// Between two declarations.
pub fn sign(at: i64) -> String {
    // What decides.
    if at > 0 {
        // above
        "+".to_owned()
    } else {
        // below
        "-".to_owned()
    }
}

pub fn sum_of(items: &crn::Shared<Vec<ItemRef>>) -> f64 {
    let mut total: f64 = 0.0;
    for item in items.borrow().iter() {
        total += item.value();
        // At the end of a loop.
    }
    total
    // At the end of a function.
}

pub fn written(names: &crn::Shared<Vec<String>>, at: i64) -> String {
    let text: &str = "# this is no comment";
    // as it is
    let names_of: Vec<String> = names.borrow().to_vec();
    // The last word.
    crn::item(&names_of, at).to_owned() + text
}

pub fn own(count: i64) -> i64 {
    // This belongs to Rust, and # that too.
    count + 1
}
// The end.

mod crn {
    #[cfg(feature = "python")]
    pub use carnelian_std::shared::python::{Shared, shared, place};
    #[cfg(not(feature = "python"))]
    pub use carnelian_std::shared::plain::{Shared, shared, place};

    /// A handle to an object shared by all its names.
    #[derive(Eq, Default)]
    pub struct Ref<T>(pub(super) Shared<T>);

    impl<T> Clone for Ref<T> {
        /// Another handle to the same object.
        fn clone(&self) -> Self { Self(self.0.clone()) }
    }

    impl<T: PartialEq> PartialEq for Ref<T> {
        /// An object always matches itself in a collection.
        fn eq(&self, other: &Self) -> bool {
            place(&self.0) == place(&other.0) || self.0 == other.0
        }
    }

    impl<T> std::ops::Deref for Ref<T> {
        type Target = Shared<T>;
        /// The pointer to this object.
        fn deref(&self) -> &Self::Target { &self.0 }
    }

    impl<T> From<T> for Ref<T> {
        /// Give the data its first handle.
        fn from(data: T) -> Self { Self(shared(data)) }
    }

    impl<T: std::fmt::Debug> std::fmt::Debug for Ref<T> {
        /// Show the data behind the handle.
        fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            std::fmt::Debug::fmt(&*self.0.borrow(), out)
        }
    }

    /// An item, counted from the end when `at` is negative, or a stop that names the line.
    #[track_caller]
    pub fn item<T>(all: &[T], at: i64) -> &T {
        let place = if at < 0 { at + all.len() as i64 } else { at };
        match usize::try_from(place).ok().and_then(|place| all.get(place)) {
            Some(item) => item,
            None => panic!("there is no item {at} in a list of {}", all.len()),
        }
    }

    /// A value as it is written in a program.
    pub fn repr<T: Repr + ?Sized>(value: &T) -> String {
        let mut out = String::new();
        value.write(&mut out);
        out
    }

    /// What can be written as in a program.
    pub trait Repr {
        /// Adds the value to a text.
        fn write(&self, out: &mut String);
    }

    impl<T: Repr + ?Sized> Repr for &T {
        fn write(&self, out: &mut String) {
            (**self).write(out);
        }
    }

    impl Repr for String {
        fn write(&self, out: &mut String) {
            self.as_str().write(out);
        }
    }

    impl Repr for str {
        fn write(&self, out: &mut String) {
            let quote = if self.contains('\'') && !self.contains('"') { '"' } else { '\'' };

            out.push(quote);
            for one in self.chars() {
                match one {
                    '\n' => *out += "\\n",
                    '\r' => *out += "\\r",
                    '\t' => *out += "\\t",
                    '\\' => *out += "\\\\",
                    _ if one == quote => out.extend(['\\', one]),
                    _ if is_printable(one) => out.push(one),

                    '\0'..='\u{ff}' => *out += &format!("\\x{:02x}", one as u32),
                    '\0'..='\u{ffff}' => *out += &format!("\\u{:04x}", one as u32),
                    _ => *out += &format!("\\U{:08x}", one as u32),
                }
            }
            out.push(quote);
        }
    }

    /// Whether Python writes this character without an escape.
    fn is_printable(one: char) -> bool {
        if one.is_ascii() {
            return !one.is_ascii_control();
        }
        let code = one as u32;
        let after = PRINTABLE.partition_point(|&(start, _)| start <= code);
        let (mut start, lengths) = PRINTABLE[after - 1];

        let mut shown = true;
        let mut length = 0;

        for &digit in lengths {
            length = length * 16 + u32::from(digit.to_ascii_uppercase() - b'A');
            if digit.is_ascii_uppercase() {
                start += length;
                if code < start {
                    return shown;
                }
                shown = !shown;
                length = 0;
            }
        }
        shown
    }

    /// Python 3.13 printable runs (Unicode 15.1.0), from scripts/printable.py.
    const PRINTABLE: &[(u32, &[u8])] = &[
        (32, b"fPcCMBcmKCGEHBBBbEBbiNBcGCdCCDBdHIbLEGbBbGBmA"),
        (1758, b"dACdLCgFOdLCdBCPBbMCBBLFbPJeKBkBBICCCbGBH"),
        (2482, b"BDECJCCCEIBECBFCbJCDBGECCbGBHBCBC"),
        (2616, b"CCBBFECCDDBHEBBHbBKDBJBDBbGBHBCBF"),
        (2748, b"KBDBDCBPECMHHBDBICCCbGBHBCBFCJCC"),
        (2891, b"DHDECBFCbCKCBGDDBEDCBBBCDCDDDMEF"),
        (3014, b"DBECBGBObFFNBDBbHBbACJBDBEHCBDCBCE"),
        (3174, b"KHbGBDBbHBKBFCJBDBEHCGCBECKBDMNBD"),
        (3346, b"dDBDBGEbACbKBDBbCDbIBJBBCHDBEGBBBIGK"),
        (3570, b"DMdKEbNcFCBBBFBbIBBBbHCFBBBHBKCEcAeIBcE"),
        (3953, b"cHBcEBPBNcFmGBBFBCbhJBECHBBBECcJBECcBBE"),
        (4792, b"HBBBECPBdJBECeDCcADbKGfGCGCciABbMDfJHbGJbI"),
        (5952, b"bEMNBDBCMfOCKGKGOBLGfJHcLFeGKbPBMEMEB"),
        (6468, b"cKCFLcMEbKGLDdOCeBBbNCLGKGOCbPdBeNDcPBhEIdM"),
        (7227, b"PDdMHcLCLIcLFcbGCGCcGCGCIBBBBBBBbPCdFBP"),
        (8134, b"OCGBbDCDBJbBbIIcPbBCCbLBNDcBPcBPiMEcjHbJLbFhbE"),
        (11126, b"cABbfNFcNBBFBCdIHCObIJHBHBHBHBHBHBHBH"),
        (11744, b"hOcCbKBfJMnGbKbABdPBfGCgHFcLBfOBfELdABhcgNDdHJbfMbElI"),
        (42752, b"mLFCBBBFbIdLDKGdIIeGIMGhELbODeOBLEcBBdHJO"),
        (43600, b"KCgHbIbMKGCGCGJHBHBdMEhOCKGclkEMbHEdBcbaEbgOCgK"),
        (64256, b"HMFFbKBFBBBCBCBhNbAblNCdGHBcAcKGdDBbDBEEF"),
        (65142, b"iHElODGCGCGCDDHBHNCCMBbKBbDBCBPCOcChL"),
        (65792, b"DEcNDfIBNDBcPcOiCbNDdBPbMEcEJbOFcLFbOBcFEOcKjO"),
        (66720, b"KGcEEcEEcIIdELMBPBHBCBLBPBHBCeDbdHJbGKI"),
        (67456, b"GBcKBJeFGCBBcMBCDBCbHBeIIJdAbDBCFcBDbLFB"),
        (67968, b"dIEbECdCBCFIBDBbNCDEKHJHeAcAcHEMJdGDbNCbL"),
        (68472, b"bKHEMHfAeJdHdDNdDHcOIKbcGbPBcKBDCCeLcLIcKbGbKcGbM"),
        (69600, b"bHJeOEcEJdOBFNbJHKGdFBbCIcHJgABbELbCBcPdOHBB"),
        (70282, b"EBPBLGdLFKGEBICCCbGBHBCBFBKCCCDCB"),
        (70487, b"BFHCHDFiLfMBFbOeIIKkGdGCcGcCeFLKGNbDdKGKdGbL"),
        (71453, b"PEbHlJdMgEfDMICBCIBCBbOBCCMJKeGICcOCLbLeI"),
        (72272, b"fDNeJHKpGJBcNBOKbNDcACbGBOeJHBCBcMDBBCBJ"),
        (73040, b"KGGBCBcFBCBGHKbdGbJHbBBcJDbMfGBPdCNdjLgGgPBF"),
        (74880, b"mEkeMgDNedAbAbGpkKceHcblJcdJHbPBKEfBBKGbOCGKeGKKBHBbF"),
        (93053, b"bDclAfLgFeLEdJHbBeAFLCObhpIIenGcKJccoHEBHBCBbcDPBbND"),
        (110933, b"BOEIbiMjaEgLFNDJHKCEbcgAcOCbHJhEdMpGKcHCeKIhAbFeG"),
        (119488, b"bEMbEMfHJbJiHfFBeHBCCBCCCEBMBBBHBeBBECI"),
        (120086, b"HBbMBEBFBBDHBbfECbcECclOPFBPefAbPGGnFHBbBCH"),
        (122915, b"CBFFdOcBBhAcNDOCKECbeAbPbBdKFBbnAcKcoGHBEBCBP"),
        (124928, b"mFCbAcJeMEKECdbBeEeMdNmCEBbLBCBBCBBKBEBBBB"),
        (126530, b"BEBBBBBBDBCBBCBBBBBBBBBBCBBCEBH"),
        (126580, b"EBEBBBKBbBFDBFBbBdECbaOcMEgEMPCPBPBcFKkO"),
        (127462, b"bNNcMEJHCOGjKdnIEbBDNDhHEfPGMEBPMEdIIKGcI"),
        (129168, b"bOCCeObfEMOCNDJHcOBHIOEJHJHjDBdHcFKeaGkgoAcAbadK"),
        (177984, b"nOCbgiCObndBPcgOjkCcbOfoCbdeLFbagAknnfApA"),
    ];
}

/// This file in Python: `python::add_to` puts it into an extension module.
#[cfg(feature = "python")]
pub mod python {
    #[allow(unused_imports)]
    use crn::ToPython as _;
    #[allow(unused_imports)]
    use pyo3::prelude::*;

    /// Adds the classes, errors and functions of this file.
    pub fn add_to(module: &pyo3::Bound<'_, pyo3::types::PyModule>) -> pyo3::PyResult<()> {
        carnelian_std::shared::python::own(module.py())?;
        module.add_function(pyo3::wrap_pyfunction!(call_sign, module)?)?;
        Ok(())
    }

    #[pyo3::pyfunction]
    #[pyo3(name = "sign", signature = (at), text_signature = "(at)")]
    fn call_sign(at: i64) -> pyo3::PyResult<String> {
        crn::run(|| super::sign(at))
    }

    /// What every binding needs.
    #[allow(dead_code)]
    pub(crate) mod crn {
        use pyo3::prelude::*;
        use pyo3::sync::PyOnceLock;
        use pyo3::IntoPyObjectExt;
        use std::cell::{Cell, RefCell};
        use std::panic::{catch_unwind, set_hook, take_hook, AssertUnwindSafe};
        use std::sync::{Once, OnceLock};

        /// How much of a value nobody else has. The rest are copies of what stays in Rust. To change one is
        /// refused, because the change would be lost.
        #[derive(Clone, Copy, PartialEq)]
        pub enum Owns {
            Nothing,
            Outside,
            All,
        }

        impl Owns {
            /// What holds for the items of a list or a dict.
            pub fn inside(self) -> Owns {
                match self {
                    Owns::All => Owns::All,
                    _ => Owns::Nothing,
                }
            }
        }

        /// What can go over to Python.
        pub trait ToPython {
            /// The value for Python.
            fn to_python(&self, py: Python<'_>, owns: Owns) -> PyResult<Py<PyAny>>;

            /// Several of them in a list.
            fn all_to_python(all: &[Self], py: Python<'_>, owns: Owns) -> PyResult<Py<PyAny>>
            where
                Self: Sized,
            {
                let items = all.iter().map(|one| one.to_python(py, owns.inside()));
                let items = items.collect::<PyResult<Vec<_>>>()?;
                closed(py, "ListCopy", pyo3::types::PyList::new(py, items)?.into_any(), owns)
            }
        }

        /// What can come from Python.
        pub trait FromPython: Sized {
            /// The value in Rust.
            fn from_python(given: &Bound<'_, PyAny>) -> PyResult<Self>;

            /// Several of them in a list.
            fn all_from_python(given: &Bound<'_, PyAny>) -> PyResult<Vec<Self>> {
                if given.is_instance_of::<pyo3::types::PyString>() {
                    let message = "a list is needed here, and this is a str";
                    return Err(pyo3::exceptions::PyTypeError::new_err(message));
                }
                let items = given.cast::<pyo3::types::PySequence>()?;
                items.try_iter()?.map(|one| Self::from_python(&one?)).collect()
            }
        }

        macro_rules! plain {
            ($($ty:ty)*) => {$(
                impl FromPython for $ty {
                    fn from_python(given: &Bound<'_, PyAny>) -> PyResult<Self> {
                        given.extract::<$ty>()
                    }
                }

                impl ToPython for $ty {
                    fn to_python(&self, py: Python<'_>, _: Owns) -> PyResult<Py<PyAny>> {
                        self.into_py_any(py)
                    }
                }
            )*};
        }
        plain!(i64 f64 bool String i8 i16 i32 u16 u32 u64 usize f32);

        // Many of these are bytes.
        impl ToPython for u8 {
            fn to_python(&self, py: Python<'_>, _: Owns) -> PyResult<Py<PyAny>> {
                self.into_py_any(py)
            }

            fn all_to_python(all: &[Self], py: Python<'_>, _: Owns) -> PyResult<Py<PyAny>> {
                Ok(pyo3::types::PyBytes::new(py, all).into_any().unbind())
            }
        }

        impl FromPython for u8 {
            fn from_python(given: &Bound<'_, PyAny>) -> PyResult<Self> {
                given.extract()
            }

            fn all_from_python(given: &Bound<'_, PyAny>) -> PyResult<Vec<Self>> {
                given.extract()
            }
        }

        impl<T: ToPython> ToPython for Vec<T> {
            fn to_python(&self, py: Python<'_>, owns: Owns) -> PyResult<Py<PyAny>> {
                T::all_to_python(self, py, owns)
            }
        }

        impl<T: FromPython> FromPython for Vec<T> {
            fn from_python(given: &Bound<'_, PyAny>) -> PyResult<Self> {
                T::all_from_python(given)
            }
        }

        impl<T: FromPython> FromPython for Option<T> {
            fn from_python(given: &Bound<'_, PyAny>) -> PyResult<Self> {
                match given.is_none() {
                    true => Ok(None),
                    false => T::from_python(given).map(Some),
                }
            }
        }

        impl<T: ToPython> ToPython for Option<T> {
            fn to_python(&self, py: Python<'_>, owns: Owns) -> PyResult<Py<PyAny>> {
                match self {
                    Some(one) => one.to_python(py, owns),
                    None => Ok(py.None()),
                }
            }
        }

        impl<T: FromPython> FromPython for Box<T> {
            fn from_python(given: &Bound<'_, PyAny>) -> PyResult<Self> {
                T::from_python(given).map(Box::new)
            }
        }

        impl<T: ToPython> ToPython for Box<T> {
            fn to_python(&self, py: Python<'_>, owns: Owns) -> PyResult<Py<PyAny>> {
                (**self).to_python(py, owns)
            }
        }

        /// Gives a list of Python the items that it has after a call.
        pub fn list_changed<T: ToPython>(
            list: &Bound<'_, pyo3::types::PyList>,
            now: &Vec<T>,
        ) -> PyResult<()> {
            let now = now.to_python(list.py(), Owns::All)?;
            list.set_slice(0, list.len(), now.bind(list.py()))
        }

        /// Puts a class or an error into the module, with the name that Python shows.
        pub fn add_type(
            module: &Bound<'_, PyModule>,
            class: Bound<'_, pyo3::types::PyType>,
            name: &str,
        ) -> PyResult<()> {
            class.setattr("__module__", module.name()?)?;
            class.setattr("__name__", name)?;
            class.setattr("__qualname__", name)?;
            module.add(name, class)
        }

        /// Puts a variant into its enum: the class for it, or its only value when it holds nothing.
        pub fn add_variant(
            of: &Bound<'_, pyo3::types::PyType>,
            class: Bound<'_, pyo3::types::PyType>,
            name: &str,
            only: Option<Py<PyAny>>,
        ) -> PyResult<()> {
            class.setattr("__module__", of.getattr("__module__")?)?;
            class.setattr("__name__", name)?;
            class.setattr("__qualname__", format!("{}.{name}", of.name()?))?;
            match only {
                Some(value) => of.setattr(name, value),
                None => of.setattr(name, class),
            }
        }

        thread_local! {
            static IS_RUNNING: Cell<bool> = const { Cell::new(false) };
            static FRAMES: RefCell<String> = const { RefCell::new(String::new()) };
        }
        static TRACEBACK: OnceLock<fn(&std::panic::PanicHookInfo<'_>) -> String> = OnceLock::new();

        /// Registers how to capture Carnelian frames when a call panics.
        pub fn set_traceback(capture: fn(&std::panic::PanicHookInfo<'_>) -> String) {
            let _ = TRACEBACK.set(capture);
        }

        /// Runs a function. When that stops, Python gets a RuntimeError, and nothing else is written.
        pub fn run<T>(call: impl FnOnce() -> T) -> PyResult<T> {
            static QUIET: Once = Once::new();
            QUIET.call_once(|| {
                let before = take_hook();

                set_hook(Box::new(move |why| {
                    if IS_RUNNING.get() {
                        if let Some(capture) = TRACEBACK.get() {
                            FRAMES.with(|slot| *slot.borrow_mut() = capture(why));
                        }
                    } else {
                        before(why);
                    }
                }));
            });

            let was_running = IS_RUNNING.replace(true);
            let ran = catch_unwind(AssertUnwindSafe(call));
            IS_RUNNING.set(was_running);

            ran.map_err(|why| {
                let frames = FRAMES.with(|slot| std::mem::take(&mut *slot.borrow_mut()));
                let text = why.downcast_ref::<String>().cloned();
                let text = text.or_else(|| why.downcast_ref::<&str>().map(|one| one.to_string()));
                let mut message = text.unwrap_or_default();
                if !frames.is_empty() {
                    message.push('\n');
                    message.push_str(&frames);
                }
                pyo3::exceptions::PyRuntimeError::new_err(message)
            })
        }

        /// Gives an exception one of the fields of its error.
        pub fn holds(exception: &Bound<'_, PyAny>, name: &str, value: PyResult<Py<PyAny>>) {
            let set = value.and_then(|value| exception.setattr(name, value));
            set.unwrap_or_else(|why| why.write_unraisable(exception.py(), None));
        }

        /// The exception for one error. Where lines of the program stop in its text, that is the exception.
        pub fn made(make: impl FnOnce() -> PyErr) -> PyErr {
            run(make).unwrap_or_else(|stop| stop)
        }

        /// The first of these, where each is caused by the one after it.
        pub fn caused(py: Python<'_>, all: Vec<PyErr>) -> PyErr {
            let mut cause = None;
            for one in all.into_iter().rev() {
                one.set_cause(py, cause);
                cause = Some(one);
            }
            cause.expect("an error gives at least its own")
        }

        /// Puts the exceptions of earlier errors behind this one, each as the `__context__` of the one before.
        pub fn after<'a>(
            py: Python<'_>,
            made: &PyErr,
            earlier: Vec<&'a (dyn std::error::Error + 'static)>,
            make: impl Fn(&'a (dyn std::error::Error + 'static)) -> PyErr,
        ) {
            let mut link = made.value(py).clone();
            for item in earlier {
                while let Ok(next) = link.getattr("__context__").and_then(|next| Ok(next.cast_into()?)) {
                    link = next;
                }
                let next = make(item);
                if link.setattr("__context__", next.value(py)).is_err() {
                    break;
                }
            }
        }

        /// The exception for an error that Python has no class for.
        pub fn other(error: &(dyn std::error::Error + 'static)) -> PyErr {
            carnelian_std::shared::python::exception(error)
        }

        /// `Name(field=value)`.
        pub fn shown<const N: usize>(
            py: Python<'_>,
            name: &str,
            fields: [(&str, Py<PyAny>); N],
        ) -> PyResult<String> {
            carnelian_std::shared::python::inside(|| {
                let mut parts = Vec::new();
                for (field, value) in fields {
                    parts.push(format!("{field}={}", value.bind(py).repr()?));
                }
                Ok(format!("{name}({})", parts.join(", ")))
            })
        }

        /// A list or dict that Python may change, or one of the class `name` that refuses it.
        pub fn closed(
            py: Python<'_>,
            name: &str,
            value: Bound<'_, PyAny>,
            owns: Owns,
        ) -> PyResult<Py<PyAny>> {
            static COPIES: PyOnceLock<Py<PyModule>> = PyOnceLock::new();
            if owns != Owns::Nothing {
                return Ok(value.unbind());
            }

            // The text stands as deep in this file as the Rust around it.
            let copies = COPIES.get_or_try_init(py, || {
                let code = py.import("textwrap")?.call_method1("dedent", (COPIES_IN_PYTHON,))?;
                let code = std::ffi::CString::new(code.extract::<String>()?)?;
                PyModule::from_code(py, &code, c"copies.py", c"copies").map(Bound::unbind)
            })?;
            Ok(copies.bind(py).getattr(name)?.call1((value,))?.unbind())
        }

        /// The classes of lists, dicts and sets that refuse to change.
        const COPIES_IN_PYTHON: &str = r#"
        def refuse(self, *args, **named):
            kind = type(self).__base__.__name__
            raise TypeError(
                f"this {kind} is a copy of what an object holds, which would not change; "
                f"make one of your own with `{kind}(...)`, and give that to the object"
            )


        def closed(base, *names):
            changes = dict.fromkeys(["__setitem__", "__delitem__", "clear", "pop", *names], refuse)
            changes["refuse"] = refuse
            changes["__repr__"] = lambda self: repr(base(self))
            changes["__reduce__"] = lambda self: (base, (base(self),))
            return type(base.__name__.title() + "Copy", (base,), {"__slots__": (), **changes})


        LISTS = ["append", "extend", "insert", "remove", "reverse", "sort", "__iadd__", "__imul__"]
        ListCopy = closed(list, *LISTS)
        DictCopy = closed(dict, "popitem", "setdefault", "update", "__ior__")

        UPDATES = ["update", "difference_update", "intersection_update", "symmetric_difference_update"]
        IN_PLACE = ["__ior__", "__iand__", "__isub__", "__ixor__"]
        SetCopy = closed(set, "add", "discard", "remove", *UPDATES, *IN_PLACE)
        "#;

        /// The error for changing an object that is a copy.
        pub fn is_a_copy(name: &str) -> PyErr {
            let message =
                format!("this {name} is a copy of what another object holds, which would not change");
            let repair = "make one of your own with `copy.copy(...)`, and give that to the object";
            pyo3::exceptions::PyTypeError::new_err(format!("{message}; {repair}"))
        }

        /// The value of a list, dict or set that a function changes. One that is a copy refuses.
        pub fn changing<T: FromPython>(given: &Bound<'_, PyAny>) -> PyResult<T> {
            if let Ok(refuse) = given.getattr("refuse") {
                refuse.call0()?;
            }
            T::from_python(given)
        }

        /// An argument with the object of Python that it comes from. A default has none.
        pub struct Given<T> {
            pub value: T,
            object: Option<Py<PyAny>>,
        }

        impl<T> Given<T> {
            /// The default of a parameter.
            pub fn new(value: T) -> Self {
                Self { value, object: None }
            }

            /// The object of Python.
            pub fn object(&self) -> Option<&Py<PyAny>> {
                self.object.as_ref()
            }
        }

        impl<'a, 'py, T: FromPython> FromPyObject<'a, 'py> for Given<T> {
            type Error = PyErr;

            fn extract(given: Borrowed<'a, 'py, PyAny>) -> PyResult<Self> {
                let value = T::from_python(&given)?;
                Ok(Self { value, object: Some(given.to_owned().unbind()) })
            }
        }

        /// Checks that an argument is not what the same call changes, and does not have it in it. In Rust these
        /// would be two, and in Python they are one.
        pub fn apart(given: Option<&Py<PyAny>>, changed: *mut pyo3::ffi::PyObject) -> PyResult<()> {
            let is_one = given.is_some_and(|given| Python::attach(|py| holds_it(given.bind(py), changed)));
            match is_one {
                true => Err(is_twice()),
                false => Ok(()),
            }
        }

        /// The error for two arguments that are one, of which one changes.
        pub fn is_twice() -> PyErr {
            let message = "one argument is changed, and another one is the same or has it inside";
            let repair = "give one of them as a copy";
            pyo3::exceptions::PyValueError::new_err(format!("{message}; {repair}"))
        }

        /// Whether `given` is an object, or a list or dict that has it inside.
        fn holds_it(given: &Bound<'_, PyAny>, object: *mut pyo3::ffi::PyObject) -> bool {
            if given.as_ptr() == object {
                return true;
            }

            let items = match given.cast::<pyo3::types::PyDict>() {
                Ok(dict) => dict.values().into_any(),
                Err(_) if given.is_instance_of::<pyo3::types::PyString>() => return false,
                Err(_) => given.clone(),
            };
            let Ok(items) = items.try_iter() else {
                return false;
            };
            items.flatten().any(|one| holds_it(&one, object))
        }
        pub use carnelian_std::shared::python::{shared, Shared};
        pub use self::shared as held;

        /// The address of a collection retained by this call.
        fn place<T>(value: &Shared<T>) -> usize {
            carnelian_std::shared::python::place(value) as usize
        }

        impl<T: FromPython> FromPython for Shared<T> {
            fn from_python(given: &Bound<'_, PyAny>) -> PyResult<Self> {
                Ok(held(T::from_python(given)?))
            }
        }

        impl<T: ToPython> ToPython for Shared<T> {
            fn to_python(&self, py: Python<'_>, owns: Owns) -> PyResult<Py<PyAny>> {
                self.borrow().to_python(py, owns)
            }
        }
    }
}
