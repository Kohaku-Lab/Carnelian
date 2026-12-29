//! Sets as text.

impl<T: Repr> Repr for indexmap::IndexSet<T> {
    fn write(&self, out: &mut String) {
        if self.is_empty() {
            *out += "set()";
            return;
        }

        out.push('{');
        for (at, one) in self.iter().enumerate() {
            if at > 0 {
                *out += ", ";
            }
            one.write(out);
        }
        out.push('}');
    }
}
