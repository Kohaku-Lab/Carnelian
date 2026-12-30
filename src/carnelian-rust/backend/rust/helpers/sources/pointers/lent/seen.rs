//! Finding an object that is only lent among others.

/// An object that is only lent, and what says that another one is equal to it.
pub struct Seen<'a, T> {
    one: &'a dyn carnelian_std::own::At<T>,
    equals: fn(&dyn carnelian_std::own::At<T>, &dyn carnelian_std::own::At<T>) -> bool,
}

impl<'a, T> Seen<'a, T> {
    /// The object with the way to compare it.
    pub fn new(
        one: &'a dyn carnelian_std::own::At<T>,
        equals: fn(&dyn carnelian_std::own::At<T>, &dyn carnelian_std::own::At<T>) -> bool,
    ) -> Self {
        Self { one, equals }
    }

    /// Whether another object is this one, or equal to it.
    pub fn is(&self, other: &dyn carnelian_std::own::At<T>) -> bool {
        std::ptr::eq(&*other.borrow(), &*self.one.borrow()) || (self.equals)(other, self.one)
    }
}
