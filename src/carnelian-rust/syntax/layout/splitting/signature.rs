//! Splitting the first line of a function.

use crate::syntax::layout::pieces::{Kind, Line};
use crate::syntax::layout::splitting::fitting::Parts;

/// Splits a `def` at its parameters, or at what it gives when it has none.
pub fn at_parameters(line: &Line, _: bool) -> Option<Vec<Line>> {
    let mut deep = 0;
    let opens = line.leaves.iter().enumerate().filter(|(_, leaf)| {
        let is_outside = deep == 0;
        match leaf.kind {
            Kind::Open => deep += 1,
            Kind::Close => deep -= 1,
            _ => {}
        }
        is_outside && leaf.kind == Kind::Open && !leaf.is("[")
    });

    // What stands in `[T: ...]` are no parameters.
    let filled = opens.into_iter().find_map(|(open, leaf)| {
        let close = line.leaves.iter().position(|other| other.id == leaf.partner)?;
        (open + 1 < close).then_some((open, close))
    });

    // Without any, what stands there is split.
    let types = || {
        let open = line.leaves.iter().position(|leaf| leaf.is("["))?;
        let close = line.leaves.iter().position(|leaf| leaf.id == line.leaves[open].partner)?;
        Some((open, close))
    };
    let (open, close) = filled.or_else(types)?;
    Parts::between(line, open, close).map(Parts::written)
}
