//! An object that goes to a place which has it itself.

/// The object, if it is of the very class that the place is for. Otherwise a stop that names the line.
pub fn exactly<T>(found: Result<T, &'static str>, class: &str, line: u32) -> T {
    match found {
        Ok(found) => found,
        Err(name) => panic!("{FILE}:{line}: cannot put {name} in own {class}; use {class}"),
    }
}
