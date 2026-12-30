//! A type of Rust that does something when the last of it is let go.
use std::rc::Rc;

/// Calls back when it is dropped.
struct Rings(Box<dyn Fn()>);

impl Drop for Rings {
    fn drop(&mut self) {
        (self.0)();
    }
}

/// Something that rings once, when nobody has it any more.
#[derive(Clone)]
#[allow(dead_code)]
pub struct Bell(Rc<Rings>);

impl Bell {
    pub fn new(rings: impl Fn() + 'static) -> Self {
        Self(Rc::new(Rings(Box::new(rings))))
    }
}

impl std::fmt::Debug for Bell {
    fn fmt(&self, to: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        to.write_str("Bell")
    }
}
