//! What a loop asks for what it goes through.

use crate::form::loops::Source;
use crate::form::plain::Plain;
use crate::form::rust::{Expr, Helper};
use crate::homes::Home;
use crate::steps::{Seen, Slot};
use crate::types::Type;

impl Plain<'_> {
    /// The parts of something that stays as it is, one after the other, as the slots have them that get them.
    pub(super) fn source(&mut self, source: &Source, gives: &[Slot]) -> Expr {
        let one = gives[0];
        if let Source::Items(of) | Source::Entries(of, _) | Source::Chars(of) | Source::Words(of) =
            source
        {
            self.note_items(*of, gives);
        }

        if let (Source::Items(of), Some(&edit)) = (source, self.cells.get(&one)) {
            let iter = if edit { "iter_mut" } else { "iter" };
            return self.inside(*of).method(iter, vec![]);
        }

        match source {
            Source::Changing(of) => self.inside_changed(*of).method("iter_mut", vec![]),
            Source::Items(of) => {
                self.slice_source(*of);
                let all = self.inside(*of).method("iter", vec![]);
                self.each(all, one)
            }
            Source::Entries(of, seen) => {
                let is_dict = matches!(self.body.slots[*of].ty.bare(), Type::Dict(..));
                let ask = match seen {
                    Seen::Keys if is_dict => "keys",
                    Seen::Values => "values",
                    Seen::Keys | Seen::Pairs => "iter",
                };
                let all = self.inside(*of).method(ask, vec![]);
                match gives {
                    [key, value] => self.both(all, *key, *value),
                    _ => self.each(all, one),
                }
            }

            Source::Chars(of) | Source::Words(of) => {
                let helper =
                    if let Source::Chars(_) = source { Helper::Chars } else { Helper::Words };
                let text = self.looked_at(*of);
                let all = self.help(helper, vec![text]);
                if matches!(self.homes.kinds[one], Home::View(_)) {
                    return all;
                }
                let all =
                    if helper == Helper::Words { all.method("into_iter", vec![]) } else { all };
                all.method("map", vec![Expr::name("str::to_owned")])
            }
        }
    }

    /// References to things, as a slot has them.
    fn each(&self, all: Expr, into: Slot) -> Expr {
        let is_view = matches!(self.homes.kinds[into], Home::View(_));
        match &self.body.slots[into].ty {
            Type::Str if is_view => all.method("map", vec![Expr::name("String::as_str")]),
            Type::Bytes if is_view => all.method("map", vec![Expr::name("Vec::as_slice")]),
            _ if is_view => all,
            ty if ty.is_plain() => all.method("copied", vec![]),
            _ => all.method("cloned", vec![]),
        }
    }

    /// References to keys and their values, as two slots have them.
    fn both(&self, all: Expr, key: Slot, value: Slot) -> Expr {
        let as_had = |slot: Slot, name: &str| {
            let is_view = matches!(self.homes.kinds[slot], Home::View(_));
            match &self.body.slots[slot].ty {
                Type::Str if is_view => format!("{name}.as_str()"),
                Type::Bytes if is_view => format!("{name}.as_slice()"),
                _ if is_view => name.to_owned(),
                ty if ty.is_plain() => format!("*{name}"),
                _ => format!("{name}.clone()"),
            }
        };

        let (key, value) = (as_had(key, "key"), as_had(value, "value"));
        if key == "key" && value == "value" {
            return all;
        }
        all.method("map", vec![Expr::Name(format!("|(key, value)| ({key}, {value})"))])
    }
}
