//! Things that somebody gets for good.

/// Gives a thing itself, and stops where another name still has it.
pub fn take_shared<T>(value: std::rc::Rc<std::cell::RefCell<T>>, line: u32) -> T {
    match std::rc::Rc::try_unwrap(value) {
        Ok(inside) => inside.into_inner(),
        Err(_) => panic!("{FILE}:{line}: this is given away, and something else still has it"),
    }
}
