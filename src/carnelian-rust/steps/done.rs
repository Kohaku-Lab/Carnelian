//! Where a name for something that stands inside of something else is not needed any more. Until then, nothing
//! may move there.

use crate::steps::{Body, Does, Line, Slot, Step};

/// Lets go of each such name behind the last line that needs it.
pub fn let_go(body: &mut Body) {
    let slots = body.slots.iter().enumerate().filter(|(_, kept)| kept.is_part);
    for slot in slots.map(|(slot, _)| slot).collect::<Vec<_>>() {
        // A value that only gets a name lives on under that one.
        let is_passed_on = body.slots[slot].name.is_none() && becomes_name(&body.lines, slot);
        if !is_passed_on {
            in_block(&mut body.lines, slot);
        }
    }
}

/// Numbers the lines from `next` on, each before those below it. Gives the next number.
pub fn number(lines: &mut [Line], mut next: usize) -> usize {
    for line in lines {
        line.number = next;
        next += 1;

        for below in line.step.below_mut() {
            next = number(below, next);
        }
    }
    next
}

/// Goes to the block in which a slot gets its first value. Gives whether that is here or below.
fn in_block(lines: &mut Vec<Line>, slot: Slot) -> bool {
    let begins = |line: &Line| matches!(line.step, Step::Name { into, .. } if into == slot);
    if !lines.iter().any(begins) {
        return lines
            .iter_mut()
            .any(|line| line.step.below_mut().into_iter().any(|below| in_block(below, slot)));
    }

    let last = lines.iter().rposition(|line| needs(&line.step, slot)).unwrap_or_default();
    let is_left = matches!(lines[last].step, Step::Leave { .. });
    if !is_left {
        let step = Step::Call { into: None, does: Does::LetGo, args: vec![slot] };
        let span = lines[last].span;
        lines.insert(last + 1, Line { number: 0, step, span });
    }
    true
}

/// Whether a step, or one below it, names a slot.
fn needs(step: &Step, slot: Slot) -> bool {
    step.slots().contains(&slot)
        || step.below().into_iter().flatten().any(|line| needs(&line.step, slot))
}

/// Whether all that ever happens to a slot is that a variable becomes the same.
fn becomes_name(lines: &[Line], slot: Slot) -> bool {
    lines.iter().any(|line| {
        let is_here = matches!(&line.step, Step::Name { place, .. }
            if place.root == slot && place.path.is_empty());
        is_here || line.step.below().into_iter().any(|below| becomes_name(below, slot))
    })
}
