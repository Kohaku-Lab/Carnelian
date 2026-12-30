//! What a shared collection shows to a generic function.

impl<T> Shown for Shared<T> where Self: Repr {}
