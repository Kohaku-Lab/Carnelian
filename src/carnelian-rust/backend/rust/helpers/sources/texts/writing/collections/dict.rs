//! Dicts as text.

impl<K: Repr, V: Repr> Repr for carnelian_std::Dict<K, V> {
    fn write(&self, out: &mut String) {
        out.push('{');
        for (at, (key, value)) in self.iter().enumerate() {
            if at > 0 {
                *out += ", ";
            }
            key.write(out);
            *out += ": ";
            value.write(out);
        }
        out.push('}');
    }
}
