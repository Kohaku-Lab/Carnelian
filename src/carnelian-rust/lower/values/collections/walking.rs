//! Going through something, and what each item is called.

use std::collections::HashSet;

use crate::imports::Shape;
use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Helper};
use crate::lower::values::calls::given;
use crate::lower::values::Rep;
use crate::program::{self, Each, ExprKind, Source, VarId};

/// How an item is taken from what holds it.
#[derive(Clone, Copy, PartialEq)]
enum By {
    /// The item itself.
    Value,
    /// A reference to it.
    Reference,
    /// A reference to a reference to it.
    Twice,
    /// A reference that can change it.
    Change,
}

/// What is known while the parts of a source are gone through.
struct Walk<'a> {
    /// The variables for the items that are still to come.
    items: std::slice::Iter<'a, VarId>,
    /// The variables that the body looks at.
    used: &'a HashSet<VarId>,
    /// The places that the body changes.
    changed: &'a [program::Expr],
}

impl Lowerer<'_> {
    /// What stands behind `for` and behind `in`.
    pub fn walk(
        &mut self,
        each: &Each,
        used: &HashSet<VarId>,
        changed: &[program::Expr],
    ) -> (String, Expr) {
        let mut walk = Walk { items: each.items.iter(), used, changed };
        self.source(&each.source, &mut walk, false)
    }

    /// The pattern for each item, and an iterator.
    pub fn walk_chained(
        &mut self,
        each: &Each,
        used: &HashSet<VarId>,
        changed: &[program::Expr],
    ) -> (String, Expr) {
        let mut walk = Walk { items: each.items.iter(), used, changed };
        self.source(&each.source, &mut walk, true)
    }

    /// A source with the pattern for its items. When something is `chained` to it, it has to be an
    /// iterator.
    fn source(&mut self, source: &Source, walk: &mut Walk, chained: bool) -> (String, Expr) {
        match source {
            Source::List(of) => self.list(of, walk, chained),
            Source::Range { from, to, step } => {
                let range = self.range(from.as_deref(), to, step.as_deref());
                (self.item(walk, By::Value), range)
            }

            Source::Enumerate { of, from } => {
                let from = from.as_ref().map_or(Expr::Int(0), |from| self.plain(from));
                let number = self.item(walk, By::Value);
                let (pattern, of) = self.source(of, walk, true);

                let numbers = Expr::Range { from: Box::new(typed(from)), to: None };
                (format!("({number}, {pattern})"), numbers.method("zip", vec![of]))
            }
            Source::Zip(parts) => {
                let parts = parts.iter().map(|part| self.source(part, walk, true));
                let zipped = parts.reduce(|(pattern, all), (next, part)| {
                    (format!("({pattern}, {next})"), all.method("zip", vec![part]))
                });
                zipped.unwrap_or(("_".to_owned(), Expr::Unit))
            }

            Source::Chars(text) => {
                let is_apart = walk.disturbs(text);
                let text = if is_apart { self.owned(text) } else { self.plain(text) };
                let chars = text.method("chars", vec![]);
                match self.item(walk, By::Value) {
                    pattern if pattern == "_" => (pattern, chars),
                    pattern => (pattern, chars.method("map", vec![Expr::name("String::from")])),
                }
            }

            Source::Rust { of, item } => self.iterator(of, item, walk),
            Source::Keys(of) => self.part_of_dict(of, walk, ["keys", "keys", "keys"]),
            Source::Values(of) => {
                self.part_of_dict(of, walk, ["values", "values_mut", "into_values"])
            }
            Source::Items(of) => self.entries_of(of, walk),
        }
    }

    /// What an iterator of a crate gives, which is an `item` in Rust.
    fn iterator(&mut self, of: &program::Expr, item: &Shape, walk: &mut Walk) -> (String, Expr) {
        let next = walk.items.as_slice().first().copied();
        let pattern = self.item(walk, By::Value);

        let (one, rep) = given(Expr::name("one"), item);
        if let (Some(next), Rep::Slice | Rep::Inside | Rep::Ref) = (next, rep) {
            self.reps[next] = rep;
        }

        // An int of another size becomes one of the language.
        let of = self.plain(of);
        match one {
            Expr::Name(_) => (pattern, of),
            one => {
                let (params, value) = (vec!["one".to_owned()], Box::new(one));
                (pattern, of.method("map", vec![Expr::Closure { params, value }]))
            }
        }
    }

    /// The items of a list.
    fn list(&mut self, of: &program::Expr, walk: &mut Walk, chained: bool) -> (String, Expr) {
        // Items that change need the list to be lent.
        if walk.next_changes(self) {
            let list = match &of.kind {
                ExprKind::Slice { of, from, to } => {
                    let (from, to) = self.ends(from.as_deref(), to.as_deref());
                    let args = vec![self.lend(of), from, to];
                    self.help(Helper::SliceMut, args)
                }
                _ => self.lend(of),
            };

            let list = match list {
                Expr::BorrowMut(list) if chained => list.method("iter_mut", vec![]),
                list @ Expr::BorrowMut(_) => list,
                list => list.method("iter_mut", vec![]),
            };
            return (self.item(walk, By::Change), list);
        }

        // A list that changes meanwhile is gone through as it was.
        if walk.disturbs(of) {
            let made = self.value(of).owned(&of.ty);
            let list = if chained { made.method("into_iter", vec![]) } else { made };
            return (self.item(walk, By::Value), list);
        }

        let by = if self.holds_references(of) { By::Twice } else { By::Reference };
        let made = self.value(of);
        let list = match (made.rep, chained) {
            (Rep::New | Rep::Place, false) => made.expr.borrow(),
            (Rep::Ref | Rep::Slice, false) => made.expr,
            _ => made.expr.method("iter", vec![]),
        };
        (self.item(walk, by), list)
    }

    /// The keys or the values of a dict. `methods` gives them to look at, to change, and apart.
    fn part_of_dict(
        &mut self,
        of: &program::Expr,
        walk: &mut Walk,
        methods: [&str; 3],
    ) -> (String, Expr) {
        let [looks, changes, apart] = methods;

        if walk.next_changes(self) {
            let of = self.place(of).expr;
            return (self.item(walk, By::Change), of.method(changes, vec![]));
        }
        if walk.disturbs(of) && looks == "keys" {
            let keys = self.plain(of).method("keys", vec![]).method("cloned", vec![]);
            let keys = keys.method("collect::<Vec<_>>", vec![]);
            return (self.item(walk, By::Value), keys);
        }

        if walk.disturbs(of) {
            let of = self.value(of).owned(&of.ty);
            return (self.item(walk, By::Value), of.method(apart, vec![]));
        }
        let of = self.plain(of);
        (self.item(walk, By::Reference), of.method(looks, vec![]))
    }

    /// The keys of a dict with their values.
    fn entries_of(&mut self, of: &program::Expr, walk: &mut Walk) -> (String, Expr) {
        let changes = walk.items.as_slice().get(1).is_some_and(|value| self.plan.changes(*value));
        let is_apart = walk.disturbs(of);

        let (key, value, of) = if changes {
            let of = self.place(of).expr.method("iter_mut", vec![]);
            (By::Reference, By::Change, of)
        } else if is_apart {
            let of = self.value(of).owned(&of.ty).method("into_iter", vec![]);
            (By::Value, By::Value, of)
        } else {
            (By::Reference, By::Reference, self.plain(of).method("iter", vec![]))
        };

        let (key, value) = (self.item(walk, key), self.item(walk, value));
        (format!("({key}, {value})"), of)
    }

    /// `from..to`, or a count with steps.
    fn range(
        &mut self,
        from: Option<&program::Expr>,
        to: &program::Expr,
        step: Option<&program::Expr>,
    ) -> Expr {
        let span = to.span;
        let from = from.map_or(Expr::Int(0), |from| self.plain(from));
        let to = self.plain(to);

        match step {
            None => Expr::Range { from: Box::new(from), to: Some(Box::new(typed(to))) },
            Some(step) => {
                let args = vec![from, to, self.plain(step), self.line(span)];
                self.help(Helper::Range, args)
            }
        }
    }

    /// The pattern for the next item, which is held as it is taken.
    fn item(&mut self, walk: &mut Walk, by: By) -> String {
        let Some(item) = walk.items.next() else {
            return "_".to_owned();
        };
        let is_plain = self.reps[*item] == Rep::Plain;

        if !is_plain {
            self.reps[*item] = match by {
                By::Value => Rep::Place,
                By::Reference | By::Twice => Rep::Ref,
                By::Change => Rep::MutRef,
            };
        }
        if !walk.used.contains(item) {
            return "_".to_owned();
        }

        let rust = self.plan.rust(*item);
        match by {
            By::Value | By::Change => rust,
            By::Reference if !is_plain => rust,
            _ => format!("&{rust}"),
        }
    }
}

impl Walk<'_> {
    /// Whether the body changes something in what is gone through.
    fn disturbs(&self, source: &program::Expr) -> bool {
        self.changed.iter().any(|place| place.overlaps(source))
    }

    /// Whether the body changes the next item where it is.
    fn next_changes(&self, lowerer: &Lowerer) -> bool {
        self.items.as_slice().first().is_some_and(|item| lowerer.plan.changes(*item))
    }
}

/// A number that says its type.
fn typed(number: Expr) -> Expr {
    match number {
        Expr::Int(number) => Expr::Name(format!("{number}_i64")),
        number => number,
    }
}
