//! Moving through all the indices of an unaliased list by mutable references.

use crate::form::loops::steps::leaves_none;
use crate::form::loops::{Source, Sources};
use crate::homes::{Home, Homes};
use crate::steps::{Does, Line, Link, Make, Slot, Step};
use crate::types::builtins::Function;

impl Sources {
    /// `for i in range(len(xs))` where the index only selects the current item.
    pub(super) fn changing(
        &mut self,
        before: &[Line],
        line: &Line,
        mentions: &[usize],
        homes: &Homes,
    ) -> bool {
        let Some((list, item, index, body)) = walk(before, line) else { return false };
        if homes.kinds[item] != Home::Item || !homes.quiet.contains(&(line.number, item)) {
            return false;
        }
        // The name is given once and used only by this lookup.
        if mentions[index] != 2 {
            return false;
        }

        let ends = |line: &&Line| matches!(&line.step, Step::Call { does: Does::LetGo, args, .. } if args == &[item]);
        let Some(drop) = body.iter().find(ends) else { return false };
        let head = before[before.len() - 3..].iter().chain(&body[..4]);
        self.left_out.extend(head.map(|line| line.number));
        self.left_out.insert(drop.number);
        self.loops.insert(line.number, (Source::Changing(list), vec![item]));
        true
    }
}

/// All the places a loop index might have another use, including outside the loop.
pub(super) fn count(lines: &[Line], mentions: &mut [usize]) {
    for line in lines {
        for slot in line.step.slots() {
            mentions[slot] += 1;
        }
        line.step.below().into_iter().for_each(|part| count(part, mentions));
    }
}

/// The source of the range, its item and index, and the lines of the loop.
fn walk<'a>(before: &[Line], line: &'a Line) -> Option<(Slot, Slot, Slot, &'a [Line])> {
    let Step::Loop { way, body } = &line.step else { return None };
    let [count, start, range] = before.last_chunk::<3>()?;
    let Step::Call { into: Some(end), does: Does::Builtin(Function::Len), args } = &count.step
    else {
        return None;
    };
    let [list] = args.as_slice() else { return None };

    let Step::Make { into: zero, what: Make::Int(0) } = start.step else { return None };
    let Step::Call { into: Some(walk), does: Does::Range { is_back: false }, args } = &range.step
    else {
        return None;
    };
    if args != &[zero, *end] {
        return None;
    }

    let [next, open, name, get] = body.first_chunk::<4>()?;
    let Step::Call { into: Some(maybe), does: Does::Next { .. }, args } = &next.step else {
        return None;
    };
    if args != &[*walk] || !leaves_none(&open.step, *maybe, *way) {
        return None;
    }

    let Step::Open { parts, .. } = &open.step else { return None };
    let Step::Name { into: index, place } = &name.step else { return None };
    if !place.path.is_empty() || parts != &[Some(place.root)] {
        return None;
    }

    let Step::Name { into: item, place } = &get.step else { return None };
    let here =
        place.root == *list && matches!(place.path.as_slice(), [Link::Item(at)] if at == index);
    here.then_some((*list, *item, *index, body))
}
