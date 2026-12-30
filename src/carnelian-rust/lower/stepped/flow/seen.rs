//! Where the steps name each slot, and what they do with it there.

use crate::steps::{Line, Link, Make, Place, Slot, Step};

/// A block, by the place of its lines in memory. The steps do not move while they are written.
pub type Block = usize;

/// The block of these lines.
pub fn block_of(lines: &[Line]) -> Block {
    lines.as_ptr() as usize
}

/// What happens to a slot at a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    /// It gets its value.
    First,
    /// It gets another one.
    Again,

    Used,
    /// An assignment takes this slot as its value.
    Assigned,
    /// In a function that gets it with each call, and so not here.
    Within,
}

/// One time that a slot is named, with the blocks around it, and whether each repeats.
#[derive(Clone, Debug)]
pub struct Seen {
    pub how: How,
    pub around: Vec<(Block, bool)>,
    /// The line of the innermost block.
    pub at: usize,
    /// Where the line only lets one slot be all of another, that other one.
    pub other: Option<Slot>,
}

/// The blocks right below a step, and whether each repeats.
pub fn below(step: &Step) -> Vec<(&[Line], bool)> {
    let repeats = matches!(step, Step::Loop { .. } | Step::Make { .. });
    step.below().into_iter().map(|lines| (lines, repeats)).collect()
}

/// Gives every time that a slot is named.
pub fn look(
    lines: &[Line],
    around: &mut Vec<(Block, bool)>,
    repeats: bool,
    found: &mut dyn FnMut(Slot, Seen),
) {
    around.push((block_of(lines), repeats));

    for (at, line) in lines.iter().enumerate() {
        let ends = match &line.step {
            Step::Name { into, place } if place.path.is_empty() => Some((*into, place.root)),
            _ => None,
        };
        in_step(&line.step, &mut |slot, how| {
            let other = ends.map(|(into, from)| if slot == into { from } else { into });
            found(slot, Seen { how, around: around.clone(), at, other });
        });

        let params = match &line.step {
            Step::Make { what: Make::Closure { params, .. }, .. } => params.as_slice(),
            _ => &[],
        };

        for (lines, repeats) in below(&line.step) {
            look(lines, around, repeats, &mut |slot, seen| match params.contains(&slot) {
                true => found(slot, Seen { how: How::Within, ..seen }),
                false => found(slot, seen),
            });
        }
    }
    around.pop();
}

/// The slots that a step itself names.
fn in_step(step: &Step, found: &mut dyn FnMut(Slot, How)) {
    match step {
        Step::Make { into, what } => {
            // What a closure looks at is seen where its lines do.
            if !matches!(what, Make::Closure { .. }) {
                what.parts().into_iter().for_each(|one| found(one, How::Used));
            }
            found(*into, How::First);
        }

        Step::Name { into, place } => {
            in_place(place, found);
            found(*into, How::First);
        }

        Step::Put { place, from } => {
            found(*from, How::Assigned);
            match place.path.is_empty() {
                true => found(place.root, How::Again),
                false => in_place(place, found),
            }
        }

        Step::Call { into, args, .. } => {
            args.iter().for_each(|arg| found(*arg, How::Used));
            into.iter().for_each(|into| found(*into, How::First));
        }
        Step::Try { into, args, error, .. } => {
            args.iter().for_each(|arg| found(*arg, How::Used));
            found(*error, How::First);
            into.iter().for_each(|into| found(*into, How::First));
        }

        Step::Choose { on, .. } => found(*on, How::Used),
        Step::Open { on, parts, .. } => {
            found(*on, How::Used);
            parts.iter().flatten().for_each(|part| found(*part, How::First));
        }
        Step::Catch { handlers, .. } => {
            handlers.iter().for_each(|one| found(one.into, How::First));
        }
        Step::Leave { with, .. } => with.iter().for_each(|with| found(*with, How::Used)),
        Step::Loop { .. } | Step::Scope { .. } | Step::Rust(_) => {}
    }
}

/// The slots on the way to a place.
fn in_place(place: &Place, found: &mut dyn FnMut(Slot, How)) {
    let how = if place.path.is_empty() { How::Assigned } else { How::Used };
    found(place.root, how);
    for link in &place.path {
        if let Link::Item(at) | Link::Key(at) = link {
            found(*at, How::Used);
        }
    }
}
