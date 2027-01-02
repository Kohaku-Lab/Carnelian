//! A single mutable access for a checked arithmetic update or text append.

use crate::form::inline::put_in;
use crate::form::plain::Plain;
use crate::form::rust::{Expr, Helper, Stmt, StmtKind};
use crate::form::updates::finding::Update;
use crate::layout::{has_upper, snake_name};
use crate::steps::{Does, Line, Link, Place, Step};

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
            (Update::Count(place, first, by), _) => {
                self.change_at(line, place, line.span, Some(first), Some(Expr::Int(by)))
            }
            (Update::Change(place, span, by), _) => self.change_at(line, place, span, None, by),
            _ => Vec::new(),
        }
    }

    /// A single access to the place being changed.
    fn change_at(
        &mut self,
        line: &Line,
        place: Place,
        span: crate::source::Span,
        initial: Option<i64>,
        by: Option<Expr>,
    ) -> Vec<StmtKind> {
        let Step::Call { does, args, .. } = &line.step else { return Vec::new() };
        let mut body = Vec::new();
        let target = self.update_target(&place, span, initial, &mut body);

        let result = if matches!(does, Does::Join) {
            let suffix = self.looked_at(args[1]);
            target.method("push_str", vec![suffix])
        } else {
            let name = match place.path.as_slice() {
                [Link::Field(field)] if has_upper(field) => self.names.fresh(&snake_name(field)),
                [Link::Field(field)] => self.names.fresh(field),
                _ => self.names.fresh("entry"),
            };

            let reference = match target {
                Expr::Deref(of) => *of,
                field => Expr::BorrowMut(Box::new(field)),
            };
            body.push(binding(&name, reference));

            let at = Expr::Name(name).deref();
            let mut value = self.made(line);
            put_in(&mut value, self.names.of(args[0]), at.clone());
            if let Some(by) = by {
                put_in(&mut value, self.names.of(args[1]), by);
            }
            body.push(StmtKind::Assign { place: at, value });
            Expr::Unit
        };

        let value = if body.is_empty() {
            result
        } else {
            let body = body.into_iter().map(|kind| Stmt { kind, span: self.span }).collect();
            Expr::block(body, result)
        };
        vec![StmtKind::Value(value)]
    }

    /// The place behind the same receiver and key that the original read used.
    fn update_target(
        &mut self,
        place: &Place,
        span: crate::source::Span,
        initial: Option<i64>,
        body: &mut Vec<StmtKind>,
    ) -> Expr {
        let root = place.root;
        match place.path.as_slice() {
            [] => self.name(root),
            [Link::Field(field)] => self.changed_field(root, field),

            [link @ (Link::Item(key) | Link::Key(key))] => {
                let table = self.names.fresh("table");
                body.push(binding(&table, self.changed(root)));
                if let Some(first) = initial {
                    let args = vec![self.key(*key), Expr::Int(first)];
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
