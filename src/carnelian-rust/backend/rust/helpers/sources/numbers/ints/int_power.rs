//! Ints to a power.

impl Int {
    /// The number to the power of `times`.
    pub fn pow(self, times: i64) -> Int {
        let overflow = "the result does not fit into int; use bigint(a) ** b";
        Int(self.0.and_then(|number| match (number, u32::try_from(times)) {
            _ if times < 0 => Err("an int to a power below 0 is no int"),
            (_, Ok(times)) => number.checked_pow(times).ok_or(overflow),
            (0 | 1, _) => Ok(number),
            (-1, _) => Ok(if times % 2 == 0 { 1 } else { -1 }),
            _ => Err(overflow),
        }))
    }
}
