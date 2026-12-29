//! An integer sum whose intermediate value may be wider than an int.

/// The sum so far.
pub struct Total(i128);

/// Begins a sum at zero.
pub fn total() -> Total {
    Total(0)
}

impl Total {
    /// Adds another term.
    pub fn add(&mut self, term: i64) {
        self.0 += i128::from(term);
    }

    /// Gives the sum or stops if it does not fit.
    pub fn finish(self, line: u32) -> i64 {
        match i64::try_from(self.0) {
            Ok(value) => value,
            Err(_) => panic!("{FILE}:{line}: the result does not fit into int"),
        }
    }
}
