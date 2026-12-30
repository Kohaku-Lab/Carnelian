//! Lists and slices as text.

impl<T: Repr> Repr for [T] {
    fn write(&self, out: &mut String) {
        out.push('[');
        for (at, one) in self.iter().enumerate() {
            if at > 0 {
                *out += ", ";
            }
            one.write(out);
        }
        out.push(']');
    }
}

impl<T: Repr> Repr for Vec<T> {
    fn write(&self, out: &mut String) {
        self.as_slice().write(out);
    }
}
