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
        let is_last = sort.reverse.is_some();
        let at = match &sort.key {
            Some(key) => self.best_by_key(list, key, is_last),
            None => self.call(Does::Best { is_last }, vec![list], Type::Int),
        };

        let into = self.slot(sort.ty.clone());
        let place = Place { root: list, path: vec![Link::Item(at)] };
        self.push(Step::Name { into, place });
        into
    }

    /// Compares each new key with the winner before evaluating the next key.
    fn best_by_key(&mut self, list: Slot, key: &Key, is_last: bool) -> Slot {
        let ty = Type::Tuple(vec![key.value.ty.clone(), Type::Int]).or_none();
        let best = self.make(Make::Nothing, ty.clone());
        self.each_number(list, |writer, at| {
            let value = writer.key_at(list, key, at);
            let next = writer.call(Does::Consider { is_last }, vec![best, value, at], ty);
            writer.put(best, next);
        });
        self.call(Does::Winner, vec![best], Type::Int)
    }

    /// One key evaluated for the current item.
    fn key_at(&mut self, list: Slot, key: &Key, at: Slot) -> Slot {
        let place = Place { root: list, path: vec![Link::Item(at)] };
        self.push(Step::Name { into: key.item, place });
        self.value(&key.value)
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
            let one = writer.key_at(list, key, at);
            let does = Does::Part(Method::Append);
            writer.push(Step::Call { into: None, does, args: vec![keys, one] });
        });
        keys
    }
}
