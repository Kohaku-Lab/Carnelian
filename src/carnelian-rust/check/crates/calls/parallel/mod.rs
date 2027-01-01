//! Parallel iterators that borrow a slice and keep their concrete mapping callback.

mod adapters;
mod held;
mod reductions;

use held::temporary;

use std::collections::HashMap;

use crate::source::Span;

/// The list annotations that can be changed together to supply a contiguous slice.
#[derive(Default)]
pub struct ListOrigins {
    pub results: HashMap<String, (Span, String, Span)>,
    pub sources: HashMap<usize, String>,
    pub aliases: HashMap<usize, usize>,
    pub borrowed: bool,
}
