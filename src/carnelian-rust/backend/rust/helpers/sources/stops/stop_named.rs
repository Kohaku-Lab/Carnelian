//! Errors that end the program, where the text of one may be empty.

/// The value, or a stop that names the line, the error and what caused it.
pub fn stop<T, E: std::error::Error>(result: Result<T, E>, line: u32) -> T {
    let error = match result {
        Ok(value) => return value,
        Err(error) => error,
    };

    let mut said = named(&error);
    let mut cause = error.source();
    while let Some(one) = cause {
        said += &format!(": {}", named(one));
        cause = one.source();
    }
    panic!("{FILE}:{line}: {said}")
}

/// What an error says, or its name if that is nothing.
fn named(error: &dyn std::error::Error) -> String {
    let said = error.to_string();
    if !said.is_empty() {
        return said;
    }

    // One of several stands in brackets behind its name there.
    let shown = format!("{error:?}");
    let name = shown.split([' ', '"', ')']).next().unwrap_or_default();
    name.trim_end_matches('(').rsplit('(').next().unwrap_or_default().to_owned()
}
