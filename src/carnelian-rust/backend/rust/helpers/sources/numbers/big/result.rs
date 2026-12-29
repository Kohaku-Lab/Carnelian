//! Results of checked operations on arbitrary-size integers.

/// The value of a calculation, or a stop at its source line.
pub fn big_result<T>(result: Result<T, &'static str>, line: u32) -> T {
    result.unwrap_or_else(|why| panic!("{FILE}:{line}: {why}"))
}
