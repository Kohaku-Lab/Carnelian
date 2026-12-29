//! Arbitrary-size integers inside other values.

impl Repr for carnelian_std::bigint::BigInt {
    /// Appends the decimal digits with their sign.
    fn write(&self, out: &mut String) {
        out.push_str(&self.to_string());
    }
}
