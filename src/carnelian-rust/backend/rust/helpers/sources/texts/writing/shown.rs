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
impl<T: Repr> Shown for Option<T> {}

impl Shown for String {
    fn shown(&self) -> String {
        self.clone()
    }
}
