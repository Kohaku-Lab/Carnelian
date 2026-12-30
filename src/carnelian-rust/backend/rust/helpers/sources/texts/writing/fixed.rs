//! Floats with some digits behind the point.

/// A float formatted with a fixed number of digits behind the point.
pub struct Fixed(f64, usize);

impl std::fmt::Display for Fixed {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.0.is_nan() {
            return out.pad("nan");
        }
        if out.width().is_none() {
            return write!(out, "{:.*}", self.1, self.0);
        }
        out.pad(&format!("{:.*}", self.1, self.0))
    }
}

/// A float with this many digits behind the point.
pub fn fixed(number: f64, digits: usize) -> Fixed {
    Fixed(number, digits)
}
