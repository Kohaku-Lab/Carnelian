//! Pointers to an object of a class or of one below it.
//!
//! - `within`: a cell that has a thing of some class in it, which may be a part of a larger one
//! - `open`: such a pointer in the handle of a class
//! - `member`: what an object answers when its class is not known
//! - `cells`: how the cell of an object answers that
//! - `macros`: what a program writes for its classes
//! - `plain`: what a pointer of one thread does with such a cell
//! - `python`: the same for a pointer that Python has, too

mod cells;
mod macros;
mod member;
mod open;
mod plain;
#[cfg(feature = "python")]
mod python;
#[cfg(test)]
mod tests;
mod within;

use std::rc::Rc;

use crate::own::guards::{Changing, Looking};
use crate::own::parts::Trail;

pub use member::{
    ask, at, equal, exact, is, name, of, place, release, same_at, Anywhere, Asks, Class, Exact,
    Handled, Member, Opened,
};
pub use open::Open;
pub use within::Within;

/// A counted pointer whose object is known only by what its cell can do.
pub trait Handle<K: ?Sized>: Clone {
    /// Wraps a counted pointer.
    fn wrap(counted: Rc<K>) -> Self;

    /// One more pointer to the same object.
    fn counted(&self) -> Rc<K>;

    /// The counted pointer itself.
    fn into_counted(self) -> Rc<K>;

    /// Where the object is.
    fn place(&self) -> *const ();

    /// The object as a `T`, to look at it.
    fn looking<T>(&self) -> Looking<'_, T>
    where
        K: Within<T>;

    /// The object as a `T`, to change it.
    fn changing<T>(&self) -> Changing<'_, T>
    where
        K: Within<T>;

    /// The way to it, for names of its parts.
    fn way<T>(&self) -> Option<Trail<'_>>
    where
        K: Within<T>;
}
