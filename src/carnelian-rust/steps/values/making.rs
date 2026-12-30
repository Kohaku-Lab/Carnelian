//! Lists, dicts and sets made from others, and questions about all that is in one.

use crate::program::{Comprehension, Expr, ExprKind, Test};
use crate::steps::writer::Writer;
use crate::steps::{Does, Link, Make, Place, Slot, Step, Way};
use crate::types::builtins::Method;
use crate::types::Type;

impl Writer {
    /// A value that takes a loop. `None` is for one that does not.
    pub fn gathered(&mut self, value: &Expr) -> Option<Slot> {
        Some(match &value.kind {
            ExprKind::Comprehension(made) => {
                self.collected(made, Make::List(Vec::new()), Method::Append, &value.ty)
            }
            ExprKind::SetComprehension(made) => {
                self.collected(made, Make::Set(Vec::new()), Method::Add, &value.ty)
            }

            ExprKind::DictComprehension(made) => {
                let into = self.make(Make::Dict(Vec::new()), value.ty.clone());
                self.each(&made.each, &mut |writer, _| {
                    let key = writer.value(&made.key);
                    let from = writer.value(&made.value);
                    let place = Place { root: into, path: vec![Link::Key(key)] };
                    writer.push(Step::Put { place, from });
                });
                into
            }

            ExprKind::Spread(parts) => self.expanded(parts, &value.ty),
            ExprKind::Options { parts, reserved } => self.options(parts, reserved, &value.ty),
            ExprKind::Test(test) => self.tested(test),
            ExprKind::Sort(sort) => self.sorted(sort, false),
            ExprKind::Sorted(sort) => self.sorted(sort, true),
            ExprKind::Best(sort) => self.best(sort),
            _ => return None,
        })
    }

    /// An expansion reads each collection before evaluating the following part.
    fn expanded(&mut self, parts: &[Expr], ty: &Type) -> Slot {
        let (empty, add) = match ty {
            Type::List(_) => (Make::List(Vec::new()), Method::Extend),
            Type::Dict(..) => (Make::Dict(Vec::new()), Method::Update),
            _ => return self.misses("this expansion"),
        };

        let into = self.make(empty, ty.clone());
        for part in parts {
            let from = self.value(part);
            self.push(Step::Call { into: None, does: Does::Part(add), args: vec![into, from] });
        }
        into
    }

    /// Merge each dictionary before the next argument may change it or have effects.
    fn options(&mut self, parts: &[Expr], reserved: &[String], ty: &Type) -> Slot {
        let mut options = None;
        for (at, part) in parts.iter().enumerate() {
            let mut args: Vec<_> = options.into_iter().collect();
            args.push(self.value(part));
            let fixed = if at + 1 == parts.len() { reserved.to_vec() } else { Vec::new() };
            options = Some(self.call(Does::Options(fixed), args, ty.clone()));
        }
        options.unwrap_or_else(|| self.make(Make::Dict(Vec::new()), ty.clone()))
    }

    /// A list or a set with a value for each item.
    fn collected(&mut self, made: &Comprehension, empty: Make, adds: Method, ty: &Type) -> Slot {
        let into = self.make(empty, ty.clone());
        self.each(&made.each, &mut |writer, _| {
            let item = writer.value(&made.element);
            writer.push(Step::Call { into: None, does: Does::Part(adds), args: vec![into, item] });
        });
        into
    }

    /// `any` or `all`, up to the first item that decides.
    fn tested(&mut self, test: &Test) -> Slot {
        let into = self.changing(Type::Bool);
        let first = self.bool(test.is_all);
        self.name(into, first);

        let end = self.way();
        let body = self.block(|writer| {
            writer.each(&test.each, &mut |writer, _| {
                let on = writer.value(&test.condition);
                let decides = writer.block(|writer| {
                    let last = writer.bool(!test.is_all);
                    writer.put(into, last);
                    writer.leave(Way::Behind(end), None);
                });

                let (yes, no) = match test.is_all {
                    true => (Vec::new(), decides),
                    false => (decides, Vec::new()),
                };
                writer.push(Step::Choose { on, yes, no });
            });
        });
        self.push(Step::Scope { way: end, body, closes: Vec::new() });
        into
    }
}
