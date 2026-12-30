//! What takes something out of a list or a dict, or puts a stretch into one.

use crate::form::rust::{Expr, Helper, StmtKind};
use crate::lower::stepped::Stepped;
use crate::steps::{Does, Slot};
use crate::types::Type;

impl Stepped<'_, '_> {
    /// The lines for what changes the place of things in a list or a dict, if a call does only that.
    pub fn edits(&mut self, does: &Does, args: &[Slot]) -> Option<Vec<StmtKind>> {
        Some(match does {
            Does::PutSlice { has } => self.put_slice(args, *has),
            Does::DeleteSlice { has } => vec![self.delete_slice(args, *has)],

            Does::LetGo => {
                let gone = Expr::call("drop", Expr::Name(self.name(args[0])));
                vec![StmtKind::Value(gone)]
            }
            Does::MovesAll => {
                let mut given = vec![self.changed_there(args[0]), self.changed_there(args[1])];
                given.push(self.low.line(self.span));
                vec![StmtKind::Value(self.low.help(Helper::MoveAll, given))]
            }

            Does::Swap => {
                let places = [1, 2].map(|at| Expr::Name(self.name(args[at])));
                self.low.plan.asks = self.asks("swapped", places.to_vec());
                let mut given = vec![self.changed_there(args[0])];
                given.extend(places);
                given.push(self.low.line(self.span));
                vec![StmtKind::Value(self.low.help(Helper::Swap, given))]
            }

            Does::Delete => {
                self.low.plan.asks = self.question(does, args);
                vec![self.delete(args[0], args[1])]
            }
            Does::Order { by_keys, has_reverse } => {
                vec![self.order(args, *by_keys, *has_reverse)]
            }
            _ => return None,
        })
    }

    /// The items of a list as a new one, which has the same objects in it.
    pub fn copied(&mut self, list: Slot) -> Expr {
        let value = self.local(list);
        match self.is_view(list) {
            true => self.low.owned(&value),
            false => self.low.plain(&value).method("clone", vec![]),
        }
    }

    /// What is in a list, to be changed.
    fn inside(&self, list: Slot) -> Expr {
        self.changed_there(list)
    }

    /// `xs[from:to:step] = items`. The items are there before the list is touched, which may be the same one.
    pub fn put_slice(&mut self, args: &[Slot], has: [bool; 3]) -> Vec<StmtKind> {
        let name = self.low.plan.fresh("items");
        let items = self.copied(args[1]);
        let held =
            StmtKind::Let { mutable: false, name: name.clone(), ty: None, value: Some(items) };

        let mut given = vec![self.inside(args[0])];
        given.extend(self.ends(&args[2..], has));
        given.extend([Expr::Name(name), self.low.line(self.span)]);
        vec![held, StmtKind::Value(self.low.help(Helper::SliceSet, given))]
    }

    /// `del xs[from:to:step]`.
    pub fn delete_slice(&mut self, args: &[Slot], has: [bool; 3]) -> StmtKind {
        let mut given = vec![self.inside(args[0])];
        given.extend(self.ends(&args[1..], has));
        given.push(self.low.line(self.span));
        StmtKind::Value(self.low.help(Helper::SliceDel, given))
    }

    /// `del entries[key]`, or `del xs[at]`.
    pub fn delete(&mut self, of: Slot, at: Slot) -> StmtKind {
        let inside = self.inside(of);
        let line = self.low.line(self.span);

        match &self.body.slots[of].ty {
            Type::Dict(..) => {
                let key = self.local(at);
                let key = self.low.key(&key);
                StmtKind::Value(self.low.help(Helper::Remove, vec![inside, key, line]))
            }

            Type::List(_) => {
                let at = Expr::Name(self.name(at));
                StmtKind::Value(self.low.help(Helper::Pop, vec![inside, at, line]))
            }
            _ => StmtKind::Value(self.no_rust("this del")),
        }
    }

    /// The ends of a stretch, each of which the program may leave out.
    fn ends(&self, given: &[Slot], has: [bool; 3]) -> Vec<Expr> {
        let mut given = given.iter();
        let end = |has: bool| match has.then(|| given.next()).flatten() {
            Some(end) => Expr::call("Some", Expr::Name(self.name(*end))),
            None => Expr::name("None"),
        };
        has.map(end).to_vec()
    }
}
