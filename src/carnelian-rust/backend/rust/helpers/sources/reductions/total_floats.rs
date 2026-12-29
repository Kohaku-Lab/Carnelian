//! A float sum that keeps what each step loses.

/// The sum so far and its correction.
pub struct FloatTotal {
    sum: f64,
    lost: f64,
}

/// Begins a sum at zero.
pub fn total_floats() -> FloatTotal {
    FloatTotal { sum: 0.0, lost: 0.0 }
}

impl FloatTotal {
    /// Adds a term and keeps the difference from its rounded sum.
    pub fn add(&mut self, term: f64) {
        let sum = self.sum;
        let next = sum + term;
        self.lost += if sum.abs() >= term.abs() { (sum - next) + term } else { (term - next) + sum };
        self.sum = next;
    }

    /// Gives the corrected sum.
    pub fn finish(self) -> f64 {
        if self.lost.is_finite() { self.sum + self.lost } else { self.sum }
    }
}
