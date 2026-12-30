//! Texts of what may hold itself.

use std::cell::RefCell;

thread_local! {
    /// Where everything stands that is written right now, from the outside to the inside.
    static WRITTEN: RefCell<Vec<*const ()>> = const { RefCell::new(Vec::new()) };
}

/// Takes the last one off, even if its text stops the program.
struct Done;

impl Drop for Done {
    fn drop(&mut self) {
        WRITTEN.with_borrow_mut(|all| all.pop());
    }
}

/// Writes an object once, however often it is in itself.
pub struct Once;

impl Once {
    /// Lets `write` add the text of an object, or adds `again` if that is what is written right now.
    pub fn write<T>(one: &T, again: &str, out: &mut String, write: impl FnOnce(&mut String)) {
        Self::write_at(std::ptr::from_ref(one).cast(), again, out, write);
    }

    /// The same for what stands at `place`.
    pub fn write_at(
        place: *const (),
        again: &str,
        out: &mut String,
        write: impl FnOnce(&mut String),
    ) {
        if WRITTEN.with_borrow(|all| all.contains(&place)) {
            return out.push_str(again);
        }

        WRITTEN.with_borrow_mut(|all| all.push(place));
        let _done = Done;
        write(out);
    }
}
