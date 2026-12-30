//! What is kept to go through something.

use crate::program::{Expr, Source};
use crate::steps::values::walks::Walk;
use crate::steps::writer::Writer;
use crate::steps::{Does, Seen, Slot};
use crate::types::Type;

impl Writer {
    /// Everything that is worked out before the first item.
    pub fn start<'a>(&mut self, source: &'a Source) -> Walk<'a> {
        match source {
            Source::List(of) => {
                let list = self.value(of);
                self.start_list(list, item_of(&of.ty), false)
            }
            Source::Chars(of) => self.start_items(of, Seen::Items, Type::Str),
            Source::Set(of) => self.start_items(of, Seen::Items, item_of(&of.ty)),
            Source::Bytes(of) => self.start_items(of, Seen::Items, Type::Int),

            Source::Keys(of) => self.start_items(of, Seen::Keys, entry_of(&of.ty).0),
            Source::Values(of) => self.start_items(of, Seen::Values, entry_of(&of.ty).1),
            Source::Items(of) => {
                let (key, value) = entry_of(&of.ty);
                let pairs = self.start_items(of, Seen::Pairs, Type::Tuple(vec![key, value]));
                Walk::Pairs(Box::new(pairs))
            }

            Source::Range { .. } => self.start_range(source, false),

            Source::Reversed(of) => self.start_back(of),
            Source::Enumerate { of, from } => {
                let of = Box::new(self.start(of));
                let from = match from {
                    Some(from) => self.value(from),
                    None => self.int(0),
                };
                let number = self.changing(Type::Int);
                self.name(number, from);
                Walk::Numbered { of, number }
            }

            Source::Zip(all) => Walk::Beside(all.iter().map(|one| self.start(one)).collect()),
            Source::Applied(made) => {
                let of = Box::new(self.start(&made.each.source));
                Walk::Applied { each: &made.each, of, element: &made.element }
            }
            Source::Rust { of, fails, .. } => {
                let walk = self.value(of);
                Walk::Next { walk, item: Type::Str, fails: fails.as_ref() }
            }
        }
    }

    /// A list or a range from its last item to its first.
    fn start_back<'a>(&mut self, of: &'a Source) -> Walk<'a> {
        if let Source::Range { .. } = of {
            return self.start_range(of, true);
        }

        match self.start(of) {
            Walk::List { list, item, .. } => self.start_list(list, item, true),
            Walk::Pairs(of) => match *of {
                Walk::List { list, item, .. } => {
                    Walk::Pairs(Box::new(self.start_list(list, item, true)))
                }
                other => other,
            },

            other => {
                self.misses("reversed of this");
                other
            }
        }
    }

    /// A list from its first item on, or from its last one back.
    fn start_list<'a>(&mut self, list: Slot, item: Type, is_back: bool) -> Walk<'a> {
        let from = match is_back {
            true => self.call(Does::Count, vec![list], Type::Int),
            false => self.int(0),
        };
        let at = self.changing(Type::Int);
        self.name(at, from);
        Walk::List { list, at, item, is_back }
    }

    /// What is in something when the walk begins.
    fn start_items<'a>(&mut self, of: &Expr, seen: Seen, item: Type) -> Walk<'a> {
        let of = self.value(of);
        let ty = Type::List(Box::new(item.clone()));
        let list = self.call(Does::Items(seen), vec![of], ty);
        self.start_list(list, item, false)
    }

    /// `range(from, to, step)`.
    fn start_range<'a>(&mut self, range: &Source, is_back: bool) -> Walk<'a> {
        let Source::Range { from, to, step } = range else {
            unreachable!("only a range has a step");
        };

        let from = from.as_ref().map(|from| self.value(from));
        let to = self.value(to);
        let from = from.unwrap_or_else(|| self.int(0));
        let step = match step {
            Some(step) => self.value(step),
            None => self.int(1),
        };
        Walk::Next { walk: self.numbers([from, to, step], is_back), item: Type::Int, fails: None }
    }
}

/// The type of what is in a list or a set.
fn item_of(ty: &Type) -> Type {
    match ty {
        Type::List(item) | Type::Set(item) => (**item).clone(),
        _ => Type::None,
    }
}

/// The types of the keys and the values of a dict.
fn entry_of(ty: &Type) -> (Type, Type) {
    match ty {
        Type::Dict(key, value) => ((**key).clone(), (**value).clone()),
        _ => (Type::None, Type::None),
    }
}
