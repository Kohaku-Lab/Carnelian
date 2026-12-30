//! The methods that a type does not have. Each table of rows ends with those, so that the compiler of Rust
//! names a method that it leaves out. A method in the names of a type cannot be one of them.
//!
//! - `collections`: for lists, dicts and sets
//! - `texts`: for texts, bytes and numbers

mod collections;
mod texts;

use crate::types::builtins::{Method, OF_BYTES, OF_DICTS, OF_FLOATS, OF_INTS, OF_LISTS, OF_SETS};
use crate::types::builtins::{OF_TEXTS, OF_TUPLES};

pub(super) use collections::{not_of_dicts, not_of_lists, not_of_sets};
pub(super) use texts::{not_of_bytes, not_of_numbers, not_of_texts, one_text, parts_of_a_text};

/// Fails to compile if a type has a method that its rows leave out.
macro_rules! every_name_has_a_row {
    ($names:expr, $absent:ident) => {
        /// Nothing is left of this once it is compiled.
        const _: () = {
            let mut at = 0;
            while at < $names.len() {
                assert!(!matches!($names[at].1, $absent!()), "a method of this type has no row");
                at += 1;
            }
        };
    };
}

every_name_has_a_row!(OF_LISTS, not_of_lists);
every_name_has_a_row!(OF_DICTS, not_of_dicts);
every_name_has_a_row!(OF_SETS, not_of_sets);
every_name_has_a_row!(OF_BYTES, not_of_bytes);
every_name_has_a_row!(OF_TEXTS, not_of_texts);
every_name_has_a_row!(OF_INTS, not_of_numbers);
every_name_has_a_row!(OF_FLOATS, not_of_numbers);
every_name_has_a_row!(OF_TUPLES, not_of_numbers);
