//! Values of any type as text.

/// What can be printed. A text stands for itself, and everything else is written as in a program.
pub trait Shown: Repr {
    /// The value as text.
    fn shown(&self) -> String {
        let mut out = String::new();
        self.write(&mut out);
        out
    }
}

impl Shown for i64 {}
impl Shown for f64 {}
impl Shown for bool {}
impl<T: Repr> Shown for Vec<T> {}

impl<T: Shown> Shown for Option<T> {
    /// The text of the value itself, or None when there is no value.
    fn shown(&self) -> String {
        self.as_ref().map_or_else(|| "None".to_owned(), Shown::shown)
    }
}

impl Shown for String {
    fn shown(&self) -> String {
        self.clone()
    }
}
