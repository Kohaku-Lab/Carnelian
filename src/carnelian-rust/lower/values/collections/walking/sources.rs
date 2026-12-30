//! What is gone through, as an iterator of Rust.

use std::collections::HashSet;

use crate::imports::Shape;
use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Helper, Stmt, StmtKind, Why};
use crate::lower::values::collections::lists::is_owned_temp;
use crate::lower::values::collections::walking::items::{typed, By, Walk};
use crate::lower::values::Rep;
use crate::program::{self, Each, ExprKind, Failing, Slot, Source, VarId};
use crate::source::Span;
use crate::types::builtins::Method;
use crate::types::Type;

impl Lowerer<'_> {
    /// What stands behind `for` and behind `in`.
    pub fn walk(
        &mut self,
        each: &Each,
        used: &HashSet<VarId>,
        changed: &[program::Expr],
    ) -> (String, Expr) {
        let mut walk = Walk { items: each.slots.iter(), used, changed };
        self.chain = None;
        self.source(&each.source, &mut walk, false)
    }

    /// The pattern for each item, and an iterator.
    pub fn walk_chained(
        &mut self,
        each: &Each,
        used: &HashSet<VarId>,
        changed: &[program::Expr],
    ) -> (String, Expr) {
        let mut walk = Walk { items: each.slots.iter(), used, changed };
        self.source(&each.source, &mut walk, true)
    }

    /// The body of the loop whose head was just made, behind the lines that this head asks for.
    pub fn with_first(first: Vec<StmtKind>, body: Vec<Stmt>, span: Span) -> Vec<Stmt> {
        first.into_iter().map(|kind| Stmt { kind, span }).chain(body).collect()
    }

    /// A source with the pattern for its items. When something is `chained` to it, it has to be an
    /// iterator.
    fn source(&mut self, source: &Source, walk: &mut Walk, chained: bool) -> (String, Expr) {
        match source {
            Source::List(of) if !walk.next_changes(self) => match &of.kind {
                ExprKind::Method { method: Method::Chars, of: text, .. }
                    if text.ty == Type::Str =>
                {
                    self.chars(text, walk)
                }
                _ => self.list(of, walk, chained),
            },

            Source::List(of) | Source::Set(of) => self.list(of, walk, chained),
            Source::Applied(one) => self.adapted(one, walk),
            Source::Bytes(of) => self.numbers(of, walk),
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

            Source::Reversed(of) => {
                let (pattern, of) = self.source(of, walk, true);
                (pattern, of.method("rev", vec![]))
            }
            Source::Zip(parts) => {
                let parts = parts.iter().map(|part| self.source(part, walk, true));
                let zipped = parts.reduce(|(pattern, all), (next, part)| {
                    (format!("({pattern}, {next})"), all.method("zip", vec![part]))
                });
                zipped.unwrap_or(("_".to_owned(), Expr::Unit))
            }

            Source::Chars(text) => self.chars(text, walk),

            Source::Rust { of, item, fails: None } => self.iterator(of, item, walk),
            Source::Rust { of, item, fails: Some(fails) } => self.failing(of, item, fails, walk),
            Source::Keys(of) => self.part_of_dict(of, walk, ["keys", "keys", "keys"]),
            Source::Values(of) => {
                self.part_of_dict(of, walk, ["values", "values_mut", "into_values"])
            }
            Source::Items(of) => self.entries_of(of, walk),
        }
    }

    /// The characters of a text, each as a part of it, or as a text of its own when it changes.
    fn chars(&mut self, text: &program::Expr, walk: &mut Walk) -> (String, Expr) {
        let next = match walk.items.as_slice().first() {
            Some(Slot::One(var)) if !self.plan.changes(*var) => Some(*var),
            _ => None,
        };

        if let (Some(next), false) = (next, walk.disturbs(text)) {
            let pattern = self.item(walk, By::Value);
            if pattern == "_" {
                return (pattern, self.plain(text).method("chars", vec![]));
            }
            self.reps[next] = Rep::Slice;
            let text = self.read(text);
            return (pattern, self.help(Helper::Chars, vec![text]));
        }

        let is_apart = walk.disturbs(text);
        let text = if is_apart { self.owned(text) } else { self.plain(text) };
        let chars = text.method("chars", vec![]);
        match self.item(walk, By::Value) {
            pattern if pattern == "_" => (pattern, chars),
            pattern => (pattern, chars.method("map", vec![Expr::name("String::from")])),
        }
    }

    /// The iterator itself, converting a consumed collection before applying adapters.
    fn rust_source(&mut self, of: &program::Expr) -> Expr {
        let source = self.plain(of);
        match &of.kind {
            program::ExprKind::Give(_) => Expr::call("std::iter::IntoIterator::into_iter", source),
            _ => source,
        }
    }

    /// What an iterator of a crate gives, which is an `item` in Rust.
    fn iterator(&mut self, of: &program::Expr, item: &Shape, walk: &mut Walk) -> (String, Expr) {
        let next = match walk.items.as_slice().first() {
            Some(Slot::One(var)) => Some(*var),
            _ => None,
        };
        let pattern = self.item(walk, By::Value);

        let (one, rep) = self.given(Expr::name("one"), item, of.span);
        if let (Some(next), Rep::Slice | Rep::Inside | Rep::Ref) = (next, rep) {
            self.reps[next] = rep;
        }

        // An int of another size becomes one of the language.
        let of = self.rust_source(of);
        match one {
            Expr::Name(_) => (pattern, of),
            one => {
                let (params, value) = (vec!["one".to_owned()], Box::new(one));
                (pattern, of.method("map", vec![Expr::Closure { params, value }]))
            }
        }
    }

    /// The same where each item may be an error. The body begins with a line that says what happens then.
    fn failing(
        &mut self,
        of: &program::Expr,
        item: &Shape,
        fails: &Failing,
        walk: &mut Walk,
    ) -> (String, Expr) {
        let pattern = self.item(walk, By::Value);
        let (mutable, own) = match pattern.strip_prefix("mut ") {
            Some(own) => (true, own.to_owned()),
            None => (false, pattern),
        };
        let is_name = own != "_" && !own.starts_with('(');
        let name = if is_name { own.clone() } else { self.plan.free("one") };

        let how = (&fails.how, fails.exit);
        let raises = std::slice::from_ref(&fails.error);
        let made = self.settled(Expr::name(&name), of, raises, how, of.span);
        let (value, _) = self.given(made, item, of.span);
        self.first.push(match own.as_str() {
            "_" => StmtKind::Value(value),
            _ => StmtKind::Let { mutable, name: own, ty: None, value: Some(value) },
        });
        (name, self.rust_source(of))
    }

    /// The items of a list.
    fn list(&mut self, of: &program::Expr, walk: &mut Walk, chained: bool) -> (String, Expr) {
        // Items that change need the list to be lent.
        if walk.next_changes(self) {
            let list = self.list_to_change(of, chained);
            return (self.item(walk, By::Change), list);
        }

        // A list that changes meanwhile is gone through as it was.
        if walk.disturbs(of) {
            let made = self.as_it_is(of);
            let list = if chained { made.method("into_iter", vec![]) } else { made };
            return (self.item(walk, By::Value), list);
        }

        if let Some(lent) = self.lent_items(of, walk, chained) {
            return lent;
        }

        // Pieces do, as long as their text stays.
        let has_name = of.cut_text().is_none();
        let is_cut_apart = !has_name && of.places().iter().any(|place| walk.disturbs(place));
        if let Some(pieces) = (!is_cut_apart).then(|| self.lent_pieces(of)).flatten() {
            let pieces = self.chained_by("iter", pieces, chained);
            return (self.item(walk, By::Piece), pieces);
        }

        if let Some(walked) = self.sorted_or_owned_list(of, walk, chained) {
            return walked;
        }

        let by = if self.holds_references(of) { By::Twice } else { By::Reference };
        let made = self.value(of);
        let list = match made.rep {
            Rep::New | Rep::Place if !chained => made.expr.borrow().as_slice(),
            _ => made.expr.as_array(),
        };
        let is_list = matches!(made.rep, Rep::New | Rep::Place | Rep::Ref | Rep::Slice);
        let list = self.chained_by("iter", list, chained || !is_list);
        (self.item(walk, by), list)
    }

    /// A list whose items change, lent for that.
    fn list_to_change(&mut self, of: &program::Expr, chained: bool) -> Expr {
        let list = match &of.kind {
            ExprKind::Slice { of, from, to, step: None } => {
                let (from, to) = self.ends(from.as_deref(), to.as_deref());
                let args = vec![self.lend(of), from, to];
                self.help(Helper::SliceMut, args)
            }
            _ => self.lend(of),
        };

        match list {
            Expr::BorrowMut(list) if chained => list.method("iter_mut", vec![]),
            list @ Expr::BorrowMut(_) => list,
            list => list.method("iter_mut", vec![]),
        }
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
            self.note_because(of, Why::Changes);
            let keys = self.plain(of).method("keys", vec![]).method("cloned", vec![]);
            let keys = keys.method("collect::<Vec<_>>", vec![]);
            return (self.item(walk, By::Value), keys);
        }

        if walk.disturbs(of) {
            let of = self.as_it_is(of);
            return (self.item(walk, By::Value), of.method(apart, vec![]));
        }
        if is_owned_temp(of) {
            let own = if looks == "keys" { "into_keys" } else { "into_values" };
            return (self.item(walk, By::Value), self.plain(of).method(own, vec![]));
        }
        let of = self.plain(of);
        (self.item(walk, By::Reference), of.method(looks, vec![]))
    }

    /// The keys of a dict with their values.
    fn entries_of(&mut self, of: &program::Expr, walk: &mut Walk) -> (String, Expr) {
        let changes = walk.items.as_slice().get(1).is_some_and(|value| self.slot_changes(value));
        let is_apart = walk.disturbs(of);

        let (key, value, of) = if changes {
            let of = self.place(of).expr.method("iter_mut", vec![]);
            (By::Reference, By::Change, of)
        } else if is_apart {
            let of = self.as_it_is(of).method("into_iter", vec![]);
            (By::Value, By::Value, of)
        } else if is_owned_temp(of) {
            let of = self.plain(of).method("into_iter", vec![]);
            (By::Value, By::Value, of)
        } else {
            (By::Reference, By::Reference, self.plain(of).method("iter", vec![]))
        };

        let (key, value) = (self.item(walk, key), self.item(walk, value));
        (format!("({key}, {value})"), of)
    }
}
