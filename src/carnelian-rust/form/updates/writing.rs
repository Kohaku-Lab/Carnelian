//! A single mutable access for a checked arithmetic update or text append.

use crate::form::plain::Plain;
use crate::form::rust::{Expr, Helper, Stmt, StmtKind};
use crate::form::updates::finding::Update;
use crate::steps::{Does, Line, Link, Place, Slot, Step};

impl Plain<'_> {
    /// The one line that replaces the read, operation and write, or a line already included in it.
    pub(crate) fn update(&mut self, line: &Line, update: Update) -> Vec<StmtKind> {
        match (update, &line.step) {
            (Update::Pieces(slot, action), _) => {
                let value = self.pieces_value(action);
                vec![self.fill(slot, value)]
            }
            (Update::Letters { text, at }, Step::Call { into: Some(walk), .. }) => {
                self.letters(line, *walk, text, at)
            }

            (Update::Letter(name), Step::Name { into, place }) => {
                let [Link::Item(i)] = place.path.as_slice() else { return Vec::new() };
                vec![self.letter(name, place.root, *i, *into)]
            }

            (Update::Group(table, key, list), Step::Call { into: Some(into), .. }) => {
                let group = self.group(table, key, list);
                vec![self.fill(*into, group)]
            }
            (Update::Count(place, first), _) => self.change_at(line, place, line.span, Some(first)),
            (Update::Change(place, span), _) => self.change_at(line, place, span, None),
            _ => Vec::new(),
        }
    }

    /// A single access to the place being changed.
    fn change_at(
        &mut self,
        line: &Line,
        place: Place,
        span: crate::source::Span,
        initial: Option<Slot>,
    ) -> Vec<StmtKind> {
        let Step::Call { does, args, .. } = &line.step else { return Vec::new() };
        let mut body = Vec::new();
        let target = self.update_target(&place, span, initial, &mut body);

        let result = if matches!(does, Does::Join) {
            let suffix = self.looked_at(args[1]);
            target.method("push_str", vec![suffix])
        } else {
            let name = self.names.fresh("entry");
            body.push(binding(&name, Expr::BorrowMut(Box::new(target))));
            let at = Expr::name(&name).deref();
            body.push(binding(self.names.of(args[0]), at.clone()));
            body.push(StmtKind::Assign { place: at, value: self.made(line) });
            Expr::Unit
        };

        let value = if body.is_empty() {
            result
        } else {
            let body = body.into_iter().map(|kind| Stmt { kind, span: self.span }).collect();
            Expr::Block { body, value: Box::new(result) }
        };
        vec![StmtKind::Value(value)]
    }

    /// The place behind the same receiver and key that the original read used.
    fn update_target(
        &mut self,
        place: &Place,
        span: crate::source::Span,
        initial: Option<Slot>,
        body: &mut Vec<StmtKind>,
    ) -> Expr {
        let root = place.root;
        match place.path.as_slice() {
            [] => self.name(root),
            [Link::Field(field)] => {
                let of = Box::new(self.inside_changed(root));
                Expr::Field { of, name: self.field(root, field) }
            }

            [link @ (Link::Item(key) | Link::Key(key))] => {
                let table = self.names.fresh("table");
                body.push(binding(&table, self.changed(root)));
                if let Some(first) = initial {
                    let args = vec![self.key(*key), self.name(first)];
                    return Expr::Name(table).method("get_or_insert_ref", args).deref();
                }

                let (helper, key) = if matches!(link, Link::Item(_)) {
                    (Helper::ItemMut, self.name(*key))
                } else {
                    (Helper::EntryMut, self.key(*key))
                };

                let args = vec![Expr::Name(table), key, self.places.line(span)];
                self.help(helper, args).deref()
            }
            _ => self.no_rust("this kind of update"),
        }
    }
}

/// A temporary that lasts for the operation only.
fn binding(name: &str, value: Expr) -> StmtKind {
    StmtKind::Let { name: name.into(), mutable: false, ty: None, value: Some(value) }
}
