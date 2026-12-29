//! An extremum over successive values.

/// The first of the best items so far, and whether any comparison failed.
pub struct Best<T> {
    item: Option<T>,
    unordered: bool,
}

/// Begins a search for a minimum or a maximum.
pub fn best<T>() -> Best<T> {
    Best { item: None, unordered: false }
}

impl<T> Best<T> {
    /// Keeps the next item only if it comes before the current one.
    pub fn consider<R>(&mut self, item: T, order: impl Fn(&T, &T) -> R)
    where
        R: Into<Option<std::cmp::Ordering>>,
    {
        if let Some(old) = &self.item {
            match order(&item, old).into() {
                Some(value) if value.is_lt() => {}
                Some(_) => return,
                None => self.unordered = true,
            }
        }
        self.item = Some(item);
    }

    /// Gives the best item, or stops if the items had no order or there were none.
    pub fn finish(self, line: u32) -> T {
        if self.unordered {
            panic!("{FILE}:{line}: NaN has no order");
        }
        match self.item {
            Some(item) => item,
            None => panic!("{FILE}:{line}: the list is empty"),
        }
    }
}
