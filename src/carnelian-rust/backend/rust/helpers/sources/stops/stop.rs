//! Errors that end the program.

/// The value, or a stop that names the line, the error and what caused it.
pub fn stop<T, E: std::error::Error>(result: Result<T, E>, line: u32) -> T {
    let error = match result {
        Ok(value) => return value,
        Err(error) => error,
    };

    let mut said = error.to_string();
    let mut cause = error.source();
    while let Some(one) = cause {
        said += &format!(": {one}");
        cause = one.source();
    }
    panic!("{FILE}:{line}: {said}")
}
