//! Programs that `rustc` refuses, each below its neighbour that compiles.
//!
//! ```no_run
//! use carnelian_std::shared::python::{shared, Attached, HandleExt};
//! let object = shared(1);
//! let kept = unsafe { Attached::enter(|at| object.clone_in(at).into_handle()) };
//! ```
//! A name does not leave the function:
//! ```compile_fail
//! use carnelian_std::shared::python::{shared, Attached, HandleExt};
//! let object = shared(1);
//! let kept = unsafe { Attached::enter(|at| object.clone_in(at)) };
//! ```
//!
//! ```no_run
//! use carnelian_std::shared::python::{shared, Attached, HandleExt};
//! let object = shared(1);
//! pyo3::Python::attach(|py| unsafe {
//!     Attached::enter(|at| py.detach(|| drop(object.clone())))
//! });
//! ```
//! Nor does the proof come along when the GIL is let go:
//! ```compile_fail
//! use carnelian_std::shared::python::{shared, Attached, HandleExt};
//! let object = shared(1);
//! pyo3::Python::attach(|py| unsafe {
//!     Attached::enter(|at| py.detach(|| drop(object.clone_in(at))))
//! });
//! ```
//!
//! ```no_run
//! use carnelian_std::shared::python::shared;
//! fn travels<T: Send>(_: T) {}
//! travels(shared(1));
//! ```
//! What is for one thread stays there, also behind a pointer:
//! ```compile_fail
//! use carnelian_std::shared::python::shared;
//! fn travels<T: Send>(_: T) {}
//! travels(shared(std::rc::Rc::new(1)));
//! ```
//! ```compile_fail
//! use carnelian_std::shared::python::shared;
//! fn travels<T: Send>(_: T) {}
//! travels(shared(std::cell::Cell::new(1)));
//! ```
//!
//! ```no_run
//! use carnelian_std::shared::python::Attached;
//! unsafe { Attached::enter(|_| ()) };
//! ```
//! Only `unsafe` code makes a proof:
//! ```compile_fail
//! use carnelian_std::shared::python::Attached;
//! Attached::enter(|_| ());
//! ```
