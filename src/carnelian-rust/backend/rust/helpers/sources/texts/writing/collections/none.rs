//! A tuple slot that holds `None`.

impl Repr for () {
    fn write(&self, out: &mut String) {
        *out += "None";
    }
}
