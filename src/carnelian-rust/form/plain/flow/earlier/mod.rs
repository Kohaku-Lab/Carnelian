//! Failures carried through the remaining scopes of a call.

mod failures;
mod results;
mod scopes;
mod walks;

pub(in crate::form::plain) use failures::attach;
