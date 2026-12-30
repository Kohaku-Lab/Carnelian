//! The kinds of a function as text, beside its steps, to read and to compare.

use crate::homes::held::{Held, Homes, Kind, Layer};
use crate::steps::{text_with, Body, Slot};

/// The slots with their kinds, and then the steps with how each slot goes on.
pub fn text(body: &Body, homes: &Homes) -> String {
    let name = |slot: Slot| body.slots[slot].name.clone().unwrap_or_else(|| format!("t{slot}"));
    let kinds = homes.kinds.iter().enumerate().filter(|(_, kind)| **kind != Kind::Value);
    let kinds = kinds.map(|(slot, kind)| format!("  {}: {}\n", name(slot), of_kind(*kind)));

    let steps = text_with(body, &|line| {
        let held = homes.held[line].iter().map(|(_, held)| of_held(*held)).collect::<Vec<_>>();
        let opened = homes.opened.iter().filter(|one| one.first == line);
        let opened = opened.map(|one| format!("{} to line {}", name(one.slot), one.last));
        let opened = opened.collect::<Vec<_>>();
        let held = if held.is_empty() { String::new() } else { format!("  # {}", held.join(", ")) };
        match opened.is_empty() {
            true => held,
            false => format!("{held}  # {line}: opens {}", opened.join(", ")),
        }
    });
    format!("{}{steps}", kinds.collect::<String>())
}

/// A kind in words.
fn of_kind(kind: Kind) -> &'static str {
    match kind {
        Kind::Value => "value",
        Kind::Shared => "pointer",
        Kind::View(Layer::Pointer) => "view of a pointer",
        Kind::View(Layer::Data) => "view",
        Kind::Change(Layer::Pointer) => "change of a pointer",
        Kind::Change(Layer::Data) => "change",
        Kind::Own => "own",
        Kind::Item => "item",
    }
}

/// How a slot goes on, in words.
fn of_held(held: Held) -> &'static str {
    match held {
        Held::Borrow => "look",
        Held::BorrowMut => "change",
        Held::Lend => "lend",
        Held::Point => "point",
        Held::Copy => "copy",
        Held::Move => "move",
        Held::TakeOut => "take out",
    }
}
