//! The one name for a list item that lives only for this round of a loop.

use crate::contracts::{Effects, Use};
use crate::homes::choosing::deciding::Deciding;
use crate::homes::choosing::ranges::Range;
use crate::homes::choosing::touching::{reaches, with_slots};
use crate::homes::choosing::uses::{From, Uses, Want};
use crate::homes::held::{Kind, Layer};
use crate::homes::is_object;
use crate::homes::reach::is_error;
use crate::steps::{Body, Does, Link, Slot, Step};
use crate::types::Type;

impl Uses {
    /// A consuming cursor transfers the item or its pointer out of the temporary option.
    pub(super) fn opened_item(&mut self, body: &Body, on: Slot, parts: &[Option<Slot>]) {
        let items = parts.iter().flatten();
        if body.slots[on].is_own && items.clone().any(|&p| body.slots[p].is_own) {
            self.wants.push((on, Want::Use(Use::Take)));
            self.fills.extend(items.map(|part| (*part, From::New)));
        } else if body.slots[on].kind == crate::steps::Kind::Yielded {
            self.wants.push((on, Want::Use(Use::Keep)));
            self.fills.extend(items.map(|part| (*part, From::Anyone)));
        } else {
            self.look(on);
            self.fills.extend(items.map(|part| (*part, From::Inside(vec![on]))));
        }
    }
}

/// What was made for somebody to have alone goes to him as it is.
pub(super) fn take_fresh(body: &Body, wants: &mut [(Slot, Want)]) {
    for (slot, want) in wants {
        let kept = &body.slots[*slot];
        let fresh = kept.name.is_none() || kept.kind == crate::steps::Kind::Packed;
        let is_for_one = kept.is_own && kept.given.is_none() && fresh;
        if is_for_one && matches!(want, Want::Use(Use::Keep | Use::Reuse)) {
            *want = Want::Use(Use::Take);
        }
    }
}

/// Whether an exclusive reference can stand for the item until the end of each round.
pub fn alone(of: &Deciding, item: Slot, range: Range) -> bool {
    let [(at, _)] = of.fills[item].as_slice() else { return false };
    if !range.has(*at) || of.before[range.first][item] {
        return false;
    }

    let Step::Name { place, .. } = &of.lines[*at].step else { return false };
    let list = place.root;
    let ty = &of.body.slots[list].ty;
    if !matches!(ty, Type::List(inner) if matches!(inner.as_ref(), Type::Own(_))) {
        return false;
    }

    let is_shared = matches!(of.kinds[list], Kind::Shared | Kind::View(Layer::Pointer));
    if !is_shared || of.fills[list].iter().any(|(line, _)| range.has(*line)) {
        return false;
    }
    let borrowed = std::slice::from_ref(ty);
    let touches = |effects: &Effects| reaches(effects, borrowed, true, of.reach);

    for line in range.first..range.end {
        if line == *at {
            continue;
        }
        let uses = &of.uses[line];
        if uses.wants.iter().any(|(one, _)| *one == item) && !field(of, item, line) {
            return false;
        }

        let others = with_slots(of.body, uses, |one| one != item);
        if touches(&of.effects[line]) || touches(&others) {
            return false;
        }
    }
    true
}

/// Only a value of a field goes on, never the name of the item or a loan of it.
fn field(of: &Deciding, item: Slot, line: usize) -> bool {
    let place = match &of.lines[line].step {
        Step::Name { into, place } if of.body.slots[*into].ty.is_plain() => place,
        Step::Put { place, from } if of.body.slots[*from].ty.is_plain() => place,
        Step::Call { does: Does::LetGo, .. } => return true,
        _ => return false,
    };
    place.root == item && matches!(place.path.as_slice(), [Link::Field(_)])
}

/// What a function of the program wants from an argument, by its first line.
pub fn given(body: &Body, arg: Slot, is_view: bool, changes: bool, generic: bool) -> Want {
    // A class implements a Rust trait on its handle, not its data.
    let ty = &body.slots[arg].ty;
    if is_view && generic && matches!(ty, Type::Class(..)) && is_object(ty) {
        return if changes { Want::Use(Use::Keep) } else { Want::Pointer };
    }

    // An error has no pointer, so its method gets the value that the caller has.
    let is_error = is_error(ty);
    match (is_view || is_error, changes) {
        (true, true) => Want::Use(Use::Change),
        _ if is_error => Want::Pointer,
        (true, false) => Want::Use(Use::Look),
        _ if body.slots[arg].is_own => Want::Use(Use::Take),
        _ => Want::Pointer,
    }
}
