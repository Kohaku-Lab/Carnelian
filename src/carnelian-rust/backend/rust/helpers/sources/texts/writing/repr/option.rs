//! Optional values as text.

impl<T: Repr> Repr for Option<T> {
    fn write(&self, out: &mut String) {
        match self {
            Some(one) => one.write(out),
            None => *out += "None",
        }
    }
}
