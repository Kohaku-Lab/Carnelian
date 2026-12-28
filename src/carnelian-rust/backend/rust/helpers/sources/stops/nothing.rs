//! Values that are not there.

/// Stops because the value on this line is empty, zero or False.
pub fn nothing(line: u32) -> ! {
    panic!("{FILE}:{line}: there is nothing here")
}
