//! An object that a program asked for its class.

/// The object by the handle for that class, or a stop that names the line when it is another one by now.
pub fn surely<T>(found: Option<T>, name: &str, line: u32) -> T {
    match found {
        Some(found) => found,
        None => panic!("{FILE}:{line}: this is no {name} any more"),
    }
}
