//! What a loop goes through, where that stays as it is until the loop is over.

mod letters;

use std::collections::{BTreeMap, BTreeSet};

use crate::form::loops::steps::{
    ends_at, entries, leaves_none, numbers, small_start, starts, uses,
};
use crate::form::rust::Copy;
use crate::homes::{Home, Homes, Layer, Reach};
use crate::source::Span;
use crate::steps::{Body, Does, Line, Make, Seen, Slot, Step};
use crate::types::builtins::Method;
use crate::types::Type;

/// Something that gives its parts one after the other.
#[derive(Clone, Debug)]
pub enum Source {
    /// The items of a list.
    Items(Slot),
    /// An exclusive reference to each item of a list.
    Changing(Slot),
    /// The entries of a dict or a set.
    Entries(Slot, Seen),
    /// The pieces of a text between its space.
    Words(Slot),
}

/// The loops of a function that can ask for what they go through.
#[derive(Clone, Debug, Default)]
pub struct Sources {
    /// By the number of the loop, what it goes through, and the slots for each round.
    pub loops: BTreeMap<usize, (Source, Vec<Slot>)>,
    /// Text cursors and values that only need a Rust `char`.
    pub letters: BTreeSet<Slot>,
    /// The numbers of the lines that only find the next item.
    pub left_out: BTreeSet<usize>,
    /// The list a loop variable comes from if the whole slice is collected.
    pub slices: Vec<(Span, Copy)>,
    /// Read-only methods on two already available records.
    pub readers: crate::form::tidy::Readers,
    /// The slice expressions walked once inside a read loan.
    pub windows: BTreeSet<usize>,
}

/// A loop as it was found, before anything says that it can be written like this.
struct Found<'a> {
    source: Source,
    gives: Vec<Slot>,
    /// The lines in front of the loop, and the first ones in it, that only find the next item.
    before: &'a [Line],
    head: &'a [Line],
    rest: &'a [Line],
    /// The slots that only these lines may use.
    inner: Vec<Slot>,
}

impl Source {
    /// What has to stay as it is.
    fn of(&self) -> Slot {
        match self {
            Source::Changing(of)
            | Source::Items(of)
            | Source::Entries(of, _)
            | Source::Words(of) => *of,
        }
    }
}

impl Sources {
    /// Those of a function.
    pub fn new(body: &Body, homes: &Homes) -> Self {
        let letters = letters::letters(body, homes);
        let mut sources = Self { letters, ..Self::default() };
        let mut mentions = Vec::new();
        if homes.quiet.iter().any(|(_, slot)| homes.kinds[*slot] == Home::Item) {
            mentions.resize(body.slots.len(), 0);
            super::changing::count(&body.lines, &mut mentions);
        }
        sources.collect(body, &body.lines, homes, &mentions);
        sources
    }

    /// Those in a block, from the inside out.
    fn collect(&mut self, body: &Body, lines: &[Line], homes: &Homes, mentions: &[usize]) {
        for (at, line) in lines.iter().enumerate() {
            line.step
                .below()
                .into_iter()
                .for_each(|below| self.collect(body, below, homes, mentions));
            let (before, behind) = (&lines[..at], &lines[at + 1..]);
            if !mentions.is_empty() && self.changing(before, line, mentions, homes) {
                continue;
            }

            let list = || items(before, line).or_else(|| numbered(before, line));
            let found = pieces(body, before, line)
                .filter(|one| {
                    !behind.iter().any(|line| one.inner.iter().any(|slot| uses(line, *slot)))
                })
                .filter(|one| self.fits(one, line.number, homes))
                .or_else(|| list().filter(|one| self.fits(one, line.number, homes)))
                .or_else(|| {
                    all_entries(before, line).filter(|one| self.fits(one, line.number, homes))
                });

            if let Some(found) = found {
                let all = found.before.iter().chain(found.head);
                self.left_out.extend(all.map(|line| line.number));
                self.loops.insert(line.number, (found.source, found.gives));
            }
        }
    }

    /// The direct walks over slices whose original list stays quiet inside a covering loan.
    pub fn windows(&mut self, body: &Body, homes: &Homes, reach: &Reach) {
        self.find_windows(body, &body.lines, homes, reach, None);
    }

    /// Marks slices followed immediately by the counter setup and one quiet loop.
    fn find_windows(
        &mut self,
        body: &Body,
        lines: &[Line],
        homes: &Homes,
        reach: &Reach,
        outer: Option<usize>,
    ) {
        for (i, line) in lines.iter().enumerate() {
            for part in line.step.below() {
                self.find_windows(body, part, homes, reach, Some(line.number));
            }

            let Some((Source::Items(tmp), _)) = self.loops.get(&line.number) else { continue };
            let [.., slice, _, _] = &lines[..i] else { continue };
            let Step::Call { into: Some(slot), does: Does::Slice { has: [_, _, false] }, args } =
                &slice.step
            else {
                continue;
            };
            if slot != tmp || body.slots[*tmp].name.is_some() || homes.kinds[*tmp] != Home::Own {
                continue;
            }

            let of = args[0];
            let Type::List(item) = body.slots[of].ty.bare() else { continue };
            let simple = matches!(&**item, Type::Int | Type::Float | Type::Bool | Type::Class(..));
            if !simple || reach.runs_at_its_end(item) || !homes.quiet.contains(&(line.number, of)) {
                continue;
            }

            let Step::Loop { body: walk, way } = &line.step else { continue };
            let Some((_, _, _, head)) = numbers(walk, *way) else { continue };
            let lent = body.slots[of].given.is_some() && homes.kinds[of] == Home::View(Layer::Data);
            let held = homes.opened.iter().any(|loan| {
                loan.slot == of && Some(loan.first) == outer && Some(loan.last) == outer
            });
            if !lent && !held {
                continue;
            }

            let rest = &walk[head.len()..];
            if rest.iter().any(|s| uses(s, *tmp)) || lines[i + 1..].iter().any(|s| uses(s, *tmp)) {
                continue;
            }
            if rest.iter().all(|s| self.passive(s, body, reach)) {
                self.windows.insert(slice.number);
            }
        }
    }

    /// Operations with no foreign work, suspension or observable destruction.
    fn passive(&self, line: &Line, body: &Body, reach: &Reach) -> bool {
        let ty = |i: Slot| &body.slots[i].ty;
        match &line.step {
            Step::Name { into, .. } => !reach.runs_at_its_end(ty(*into)),
            Step::Leave { with: None, .. } => true,
            Step::Put { place, .. } => {
                place.path.is_empty()
                    && !reach.runs_at_its_end(ty(place.root))
                    && !matches!(ty(place.root), Type::Class(..))
            }

            Step::Make { what: Make::Int(_) | Make::Limit(_) | Make::Float(_), .. } => true,
            Step::Make { what: Make::Tuple(parts), .. } => parts
                .iter()
                .all(|i| matches!(ty(*i), Type::Str | Type::Int | Type::Float | Type::Bool)),
            Step::Choose { yes, no, .. } => {
                yes.iter().chain(no).all(|s| self.passive(s, body, reach))
            }

            Step::Call { does: Does::Compare(_) | Does::Compute(_), args, .. } => {
                args.iter().all(|s| matches!(ty(*s), Type::Int | Type::Float | Type::Bool))
            }
            Step::Call { does: Does::Method { class, name, .. }, .. } => {
                self.readers.knows(class, name)
            }
            _ => false,
        }
    }

    /// Whether a slot already names the item given by the iterator itself.
    pub fn direct(&self, item: Slot) -> bool {
        self.loops
            .values()
            .any(|(source, slots)| matches!(source, Source::Changing(_)) && slots.contains(&item))
    }

    /// Whether a loop can be written like this.
    fn fits(&self, found: &Found, number: usize, homes: &Homes) -> bool {
        let of = found.source.of();
        let is_had =
            |slot: &Slot| !matches!(homes.kinds[*slot], Home::Change(_) | Home::Item | Home::Own);
        let uses_inner = |line: &Line| found.inner.iter().any(|slot| uses(line, *slot));

        homes.quiet.contains(&(number, of))
            && found.gives.iter().all(is_had)
            && !found.rest.iter().any(|line| self.names(line, of) || uses_inner(line))
    }

    /// Whether a line, or one below it, gives a name to something in this. It would have to be open then.
    fn names(&self, line: &Line, of: Slot) -> bool {
        let is_name = matches!(&line.step, Step::Name { place, .. }
            if place.root == of && !place.path.is_empty());
        let mut below = line.step.below().into_iter().flatten();
        (is_name && !self.left_out.contains(&line.number)) || below.any(|line| self.names(line, of))
    }
}

/// A loop through the items of a list.
fn items<'a>(before: &'a [Line], line: &'a Line) -> Option<Found<'a>> {
    let Step::Loop { way, body } = &line.step else { return None };
    let (list, number, item, head) = numbers(body, *way)?;

    // The number begins right before the loop, and only the loop counts with it.
    let begins = before.last_chunk::<2>()?;
    let rest = &body[head.len()..];
    let source = Source::Items(list);
    let found =
        Found { source, gives: vec![item], before: begins, head, rest, inner: vec![number] };
    starts(begins, number).then_some(found)
}

/// A list with a separate, constant starting number for `enumerate`.
fn numbered<'a>(before: &'a [Line], line: &'a Line) -> Option<Found<'a>> {
    let [earlier @ .., start, count] = before else { return None };
    let Step::Make { into, what: Make::Int(from) } = start.step else { return None };
    let Step::Name { place, .. } = &count.step else { return None };
    if place.root != into || !place.path.is_empty() || !small_start(from) {
        return None;
    }

    items(earlier, line)
}

/// A loop through a list of the pieces of a text, which nobody else asks for.
fn pieces<'a>(body: &Body, before: &'a [Line], line: &'a Line) -> Option<Found<'a>> {
    let mut found = items(before, line)?;
    let Source::Items(list) = found.source else { return None };
    let at = before.len().checked_sub(3)?;

    let Step::Call { into: Some(into), does, args } = &before[at].step else { return None };
    let [text] = args.as_slice() else { return None };
    let is_text = *into == list && *body.slots[*text].ty.bare() == Type::Str;
    found.source = match does {
        Does::Part(Method::Split) if is_text => Source::Words(*text),
        _ => return None,
    };
    found.inner.push(list);
    found.before = &before[at..];
    Some(found)
}

/// A loop through the entries of a dict or a set.
fn all_entries<'a>(before: &'a [Line], line: &'a Line) -> Option<Found<'a>> {
    let Step::Loop { way, body } = &line.step else { return None };
    let begins = before.last_chunk::<1>()?;
    let Step::Call { into: Some(walk), does: Does::Walk, args } = &begins[0].step else {
        return None;
    };
    let [of] = args.as_slice() else { return None };

    let (seen, maybe, item) = entries(body, *walk, *of)?;
    if !leaves_none(&body[1].step, maybe, *way) {
        return None;
    }
    let mut inner = vec![*walk, maybe];
    let (gives, count) = match seen {
        Seen::Pairs => {
            inner.push(item);
            (ends_at(&body[2..], item)?, 4)
        }
        _ => (vec![item], 2),
    };

    let (head, rest) = body.split_at(count);
    Some(Found { source: Source::Entries(*of, seen), gives, before: begins, head, rest, inner })
}
