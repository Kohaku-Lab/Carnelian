//! Containers shared between arguments and results of a call made without the GIL.

/// Handles in the order that the private function numbers them.
#[derive(Default)]
pub struct Returned {
    handles: Vec<Option<Box<dyn std::any::Any>>>,
    aliases: std::vec::IntoIter<(usize, usize)>,
}

impl Returned {
    /// A position occupied by an owned collection.
    pub fn skip(&mut self) {
        self.handles.push(None);
    }

    /// A mutable argument that may occur again in the result.
    pub fn keep<T: 'static>(&mut self, value: &Shared<T>) {
        self.handles.push(Some(Box::new(value.clone())));
    }

    /// A read-only argument and the plain data for the call.
    pub fn read<T: Clone + 'static>(&mut self, value: Shared<T>) -> T {
        let data = (*value.borrow()).clone();
        self.handles.push(Some(Box::new(value)));
        data
    }

    /// The repeated positions in the result, each paired with its first occurrence.
    pub fn same(&mut self, pairs: Vec<(usize, usize)>) {
        self.aliases = pairs.into_iter();
    }

    /// One container in the result, or a handle to a container already seen.
    pub fn give<T: 'static>(&mut self, make: impl FnOnce(&mut Self) -> T) -> Shared<T> {
        let at = self.handles.len();
        self.skip();
        if let Some(&(_, first)) = self.aliases.as_slice().first().filter(|(k, _)| *k == at) {
            self.aliases.next();
            return self.handles[first].as_ref()
                .and_then(|one| one.downcast_ref::<Shared<T>>())
                .expect("a repeated container has the type of its first occurrence").clone();
        }

        let value = held(make(self));
        self.handles[at] = Some(Box::new(value.clone()));
        value
    }
}
