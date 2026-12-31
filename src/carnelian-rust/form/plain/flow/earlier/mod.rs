//! Failures carried through the remaining scopes of a call.

mod failures;
mod results;
mod scopes;

pub(in crate::form::plain) use failures::attach;
