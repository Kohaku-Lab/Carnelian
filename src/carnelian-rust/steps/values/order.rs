//! Lists in order.

use crate::program::{Key, Sort};
use crate::steps::writer::Writer;
use crate::steps::{Does, Link, Make, Place, Slot, Step};
use crate::types::builtins::Method;
use crate::types::Type;

impl Writer {
    /// Brings a list into order, or gives a new one that is. Every key is there before anything moves.
    pub fn sorted(&mut self, sort: &Sort, is_new: bool) -> Slot {
        let mut list = self.value(&sort.list);
        if is_new {
            let ty = Type::List(Box::new(sort.ty.clone()));
            list = self.call(Does::Items, vec![list], ty);
        }
        let reverse = sort.reverse.as_ref().map(|reverse| self.value(reverse));

        // A key that looks at the list finds it empty.
        let place = list;
        if sort.key.is_some() && !is_new {
            list = self.make(Make::List(Vec::new()), self.slots[place].ty.clone());
            self.moves_all(place, list);
        }
        let keys = sort.key.as_ref().map(|key| self.keys(list, key));

        let does = Does::Order { by_keys: keys.is_some(), has_reverse: reverse.is_some() };
        let args = std::iter::once(list).chain(keys).chain(reverse).collect();
        self.push(Step::Call { into: None, does, args });
        if place != list {
            self.moves_all(list, place);
        }
        place
    }

    /// The best item of a list by its key, which stays where it is. Of several that are as good it is the first.
    pub fn best(&mut self, sort: &Sort) -> Slot {
        let list = self.value(&sort.list);
        let keys = sort.key.as_ref().map(|key| self.keys(list, key));

        let is_last = sort.reverse.is_some();
        let at = self.call(Does::Best { is_last }, vec![keys.unwrap_or(list)], Type::Int);
        let into = self.slot(sort.ty.clone());
        let place = Place { root: list, path: vec![Link::Item(at)] };
        self.push(Step::Name { into, place });
        into
    }

    /// Moves all items from one list to another.
    fn moves_all(&mut self, from: Slot, to: Slot) {
        self.push(Step::Call { into: None, does: Does::MovesAll, args: vec![from, to] });
    }

    /// A list with a key for each item.
    fn keys(&mut self, list: Slot, key: &Key) -> Slot {
        let ty = Type::List(Box::new(key.value.ty.clone()));
        let keys = self.make(Make::List(Vec::new()), ty);

        self.each_number(list, |writer, at| {
            let place = Place { root: list, path: vec![Link::Item(at)] };
            writer.push(Step::Name { into: key.item, place });
            let one = writer.value(&key.value);
            let does = Does::Part(Method::Append);
            writer.push(Step::Call { into: None, does, args: vec![keys, one] });
        });
        keys
    }
}
