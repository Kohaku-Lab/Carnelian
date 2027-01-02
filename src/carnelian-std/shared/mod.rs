//! Pointers to objects that several names hold, in two kinds that are used alike.
//!
//! - `plain`: for one thread, with nothing to check
//! - `crossing`: the way of plain data into such objects and back
//! - `python`: for objects that Python has, too, and so all of its threads

pub mod crossing;
pub mod plain;
#[cfg(feature = "python")]
pub mod python;

/// A worker-owned field whose local handle is needed again on the receiving thread.
#[doc(hidden)]
pub trait Deliver: Sized {
    /// The field in transit, before it is available to the caller.
    fn deliver(self) -> impl FnOnce() -> Self + Send;
}

impl<T: Send> Deliver for plain::Shared<T> {
    /// Only the field's data crosses the boundary.
    fn deliver(self) -> impl FnOnce() -> Self + Send {
        let value = plain::alone(self).expect("a worker field is still held elsewhere");
        move || plain::shared(value)
    }
}

#[cfg(feature = "python")]
impl<T: Send + Sync> Deliver for python::Shared<T> {
    /// The Python handle itself can move without accessing it on the worker.
    fn deliver(self) -> impl FnOnce() -> Self + Send {
        move || self
    }
}
