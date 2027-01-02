//! Links between raised families, including the type of the handle at each link.

use std::error::Error;
use std::marker::PhantomData;
use std::rc::Rc;

use super::{Cause, Family, Index, Record, Root, Runtime, Thrown, Type, Value};

/// A constructor for the original handle, distinct from the payload's family.
pub(super) type Handle = fn(Rc<Record>) -> Rc<dyn Error>;

/// The same error as the concrete family that was supplied to `from`.
fn wrap<K: Family + 'static>(record: Rc<Record>) -> Rc<dyn Error> {
    Rc::new(Thrown::<K>(record, PhantomData))
}

/// The record and handle of one built-in family, if this is such a cause.
fn family<K: Family + 'static>(cause: &(dyn Error + 'static)) -> Option<(Rc<Record>, Handle)> {
    let one = cause.downcast_ref::<Thrown<K>>()?;
    Some((one.0.clone(), wrap::<K>))
}

/// The original handle of an explicit cause, or an explicit absence.
#[derive(Clone)]
pub(super) struct Link(pub Option<Rc<dyn Error>>);

impl Link {
    /// One step towards the earliest error. Other live handles retain the same chain.
    pub fn next(&mut self) -> Option<(Rc<Record>, Handle)> {
        let value = self.0.as_deref()?;
        let found = family::<Root>(value)
            .or_else(|| family::<Value>(value))
            .or_else(|| family::<Type>(value))
            .or_else(|| family::<Runtime>(value))
            .or_else(|| family::<Index>(value))?;
        self.0 = None;
        Some(found)
    }
}

impl Drop for Link {
    /// Release uniquely held causes in order without recursing through their handles.
    fn drop(&mut self) {
        while let Some((mut link, _)) = self.next() {
            let Some(record) = Rc::get_mut(&mut link) else { break };
            let Cause::Given(next) = &mut record.cause else { break };
            self.0 = next.0.take();
        }
    }
}
