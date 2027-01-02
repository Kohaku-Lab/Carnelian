//! What the lines of a function copy, for `carnelian explain`. One more pointer to a thing is no copy of it.

use std::collections::HashMap;

use crate::contracts::{Contract, Gives};
use crate::form::plain::{Places, Plain};
use crate::form::rust::{
    Copy, Expr, Function as RustFunction, Param, Producer, Scan, Stmt, StmtKind, Why,
};
use crate::homes::{is_object, Home};
use crate::source::Span;
use crate::steps::{Does, Slot};
use crate::types::builtins::Method;
use crate::types::Type;

/// What the lines of a function copy, how often they ask for that, and where they look for a character.
#[derive(Default)]
pub struct Told {
    pub copies: Vec<Copy>,
    pub clones: usize,
    /// For each function of a crate and each method with a dot before it, whether it gives a text of its own.
    pub texts: HashMap<String, bool>,
    pub scans: Vec<Scan>,
    pub indexed: Vec<Span>,
}

/// What a copy looks like in the lines that a function has at the end.
const SIGNS: [&str; 11] = [
    ".to_owned()",
    "name: \"extend_from_slice\"",
    "name: \"to_owned\"",
    "name: \"to_vec\"",
    "name: \"clone\"",
    "name: \"cloned\"",
    "str::to_owned",
    ".to_vec()",
    ".cloned()",
    ".clone()",
    ".extend_from_slice(",
];

impl Plain<'_> {
    /// A producer keeps borrowed inputs beyond the call that created it.
    pub(super) fn retain_input(&mut self, producer: &mut Producer, param: &Param, slot: Slot) {
        if !param.ty.starts_with('&') {
            return;
        }
        let kept = &self.body.slots[slot];
        let len = kept.name.as_ref().map_or(0, String::len);
        let span = Span::new(kept.site, kept.site + len);
        let outer = std::mem::replace(&mut self.span, span);
        let value = Some(self.another(slot));
        self.span = outer;

        let name = param.name.clone();
        let kind = StmtKind::Let { name, mutable: false, ty: None, value };
        producer.inputs.push(Stmt { kind, span });
    }

    /// Notes that what a slot has is copied, since the slot keeps it.
    pub fn note_kept(&mut self, slot: Slot) {
        if self.is_written_there(slot) {
            return;
        }
        let (ty, why) = (self.body.slots[slot].ty.clone(), self.why(slot));
        self.note(self.said_at(slot), ty, why);
    }

    /// Notes that a slot gets a copy of something that stands elsewhere.
    pub fn note_part(&mut self, into: Slot) {
        if self.is_written_there(into) {
            return;
        }
        let why = self.why_part(into);
        self.note(self.span, self.body.slots[into].ty.clone(), why);
    }

    /// Notes that something keeps what is in a list as well as the list.
    pub fn note_together(&mut self, list: Slot) {
        let (span, ty) = (self.said_at(list), self.body.slots[list].ty.clone());
        self.note_whole(span, ty, Why::Together);
    }

    /// Notes that a loop has copies of what it goes through.
    pub fn note_items(&mut self, of: Slot, gives: &[Slot]) {
        for one in gives {
            if !matches!(self.homes.kinds[*one], Home::View(_) | Home::Change(_)) {
                let why = Why::ItemOf(self.body.slots[of].name.clone());
                self.note(self.said_at(*one), self.body.slots[*one].ty.clone(), why);
            }
        }
    }

    /// The source of a possible bulk copy, with the loop containing the collection.
    pub fn slice_source(&mut self, of: Slot) {
        let span = self.said_at(of);
        let ty = self.body.slots[of].ty.clone();
        let copy = Copy { span, ty, why: Why::Together, is_repeated: self.turns > 0 };
        self.sources.slices.push((self.span, copy));
    }

    /// Notes a whole-slice copy only when collection emits `to_vec`.
    pub fn collected_slice(&mut self, span: Span) {
        if let Some((_, copy)) = self.sources.slices.iter().find(|(at, _)| *at == span) {
            self.record(copy.clone());
        }
    }

    /// Notes what the Rust of an operation copies.
    pub fn note_operation(
        &mut self,
        contract: &Contract,
        does: &Does,
        args: &[Slot],
        into: Option<Slot>,
    ) {
        if !SIGNS.iter().any(|sign| contract.rust.contains(sign)) || args.is_empty() {
            return;
        }
        match does {
            Does::Builtin(one) if one.is_clone() => self.told.clones += 1,
            Does::Part(Method::Copy) => self.told.clones += 1,
            Does::Part(Method::Extend | Method::Update) => self.note_together(args[1]),
            // Bytes of a text are something new.
            Does::Part(Method::Encode) => {}

            _ if contract.gives == Gives::Shared => {
                let ty = self.body.slots[args[0]].ty.clone();
                self.note_whole(self.span, ty, Why::Together);
            }
            _ => {
                let Some(into) = into else { return };
                let name = self.body.slots[args[0]].name.clone();
                let why = name.map_or(Why::Kept, Why::PartOf);
                self.note(self.span, self.body.slots[into].ty.clone(), why);
            }
        }
    }

    /// Notes that a call into a crate copies something on its way there or back, where it had `before` copies.
    pub fn note_crossing(&mut self, value: &Expr, before: usize, slot: Slot) {
        if count(value) > before && !self.is_written_there(slot) {
            self.note(self.said_at(slot), self.body.slots[slot].ty.clone(), Why::Kept);
        }
    }

    /// Notes that a value of this type is copied, unless that is only one more pointer.
    pub fn note(&mut self, span: Span, ty: Type, why: Why) {
        let is_pointer = is_object(ty.bare())
            || matches!(ty.bare(), Type::Function(_) | Type::Iterator(_) | Type::Any(..));
        if !is_pointer && !ty.is_plain() {
            self.note_whole(span, ty, why);
        }
    }

    /// Notes that there is another list, dict or set with the same things.
    pub fn note_whole(&mut self, span: Span, ty: Type, why: Why) {
        self.record(Copy { span, ty, why, is_repeated: self.turns > 0 });
    }

    /// Records at most one copy for each place in the source.
    fn record(&mut self, one: Copy) {
        if !self.told.copies.iter().any(|other| other.span == one.span) {
            self.told.copies.push(one);
        }
    }

    /// Notes that a text is gone through from its start to find a character.
    pub fn note_scan(&mut self) {
        let one = Scan { span: self.span, is_repeated: self.turns > 0 };
        if !self.told.scans.contains(&one) {
            self.told.scans.push(one);
        }
    }

    /// Where the line at hand says the name of a slot, or where that comes from if it has none.
    fn said_at(&self, slot: Slot) -> Span {
        let Some(name) = self.body.slots[slot].name.as_deref() else {
            return self.made_at(slot).unwrap_or(self.span);
        };

        // Each time that a line says it may be a copy of its own.
        let all = self.places.names_in(self.span, name);
        let is_new = |span: &&Span| !self.told.copies.iter().any(|one| one.span == **span);
        *all.iter().find(is_new).or(all.last()).unwrap_or(&self.span)
    }
}

/// The copies that the lines of a function still make, now that they are written as they stay.
pub fn still_there(copies: Vec<Copy>, made: &mut RustFunction, places: Places<'_>) -> Vec<Copy> {
    if copies.is_empty() {
        return Vec::new();
    }
    let mut spans = Vec::new();
    if let Some(producer) = &mut made.producer {
        collect(&mut producer.inputs, &mut spans);
    }
    collect(&mut made.body, &mut spans);

    // The value of a line may stand in another one now, as far as that is for the same line of the program.
    let is_there = |one: &Copy| spans.iter().any(|span| places.meet(one.span, *span));
    copies.into_iter().filter(is_there).collect()
}

/// How often the Rust of a value copies something.
pub fn count(value: &Expr) -> usize {
    let text = format!("{value:?}");
    SIGNS.iter().map(|sign| text.matches(sign).count()).sum()
}

/// The parts of the program that lines with a copy come from.
fn collect(lines: &mut [Stmt], spans: &mut Vec<Span>) {
    for line in lines {
        if line.kind.values().into_iter().any(|value| count(value) > 0) {
            spans.push(line.span);
        }

        line.kind.blocks_mut().into_iter().for_each(|below| collect(below, spans));
        line.kind.values_mut().into_iter().for_each(|value| collect_in(value, spans));
    }
}

/// The same for the lines in a value.
fn collect_in(value: &mut Expr, spans: &mut Vec<Span>) {
    value.change_lines(|below| collect(below, spans));
    value.all_parts_mut().into_iter().for_each(|part| collect_in(part, spans));
}
