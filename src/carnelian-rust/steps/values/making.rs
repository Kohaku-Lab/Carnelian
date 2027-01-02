//! Lists, dicts and sets made from others, and questions about all that is in one.

use crate::program::{Comprehension, Expr, ExprKind, Test};
use crate::steps::writer::Writer;
use crate::steps::{Does, Link, Make, Place, Slot, Step, Way};
use crate::types::builtins::{Function, Method};
use crate::types::{Size, Type};

impl Writer {
    /// An int in a slot.
    pub fn int(&mut self, value: i64) -> Slot {
        self.make(Make::Int(value), Type::Int)
    }

    /// A fixed array of strings can compare their slices without keeping a copy.
    pub(super) fn choices(&mut self, of: &Expr, item: &Expr) -> Vec<Slot> {
        let [group, key] = self.as_written(of, item);
        let direct = matches!(item.kind, ExprKind::Local(_) | ExprKind::Text(_));
        if let ExprKind::Fixed(items) = &of.kind {
            let literals = items.iter().all(|part| matches!(part.kind, ExprKind::Text(_)));
            if direct && item.ty == Type::Str && literals {
                self.slots[group].kind = crate::steps::Kind::TextChoices;
            }
        }
        vec![group, key]
    }

    /// A value that takes a loop. `None` is for one that does not.
    pub fn gathered(&mut self, value: &Expr) -> Option<Slot> {
        Some(match &value.kind {
            ExprKind::Comprehension(made) if made.together => self.batch(made, &value.ty),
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

            ExprKind::Builtin { function: Function::Sum, args } if args.len() == 2 => {
                self.sum_from(&args[0], &args[1], &value.ty)
            }
            ExprKind::Builtin { function: Function::FromKeys, args } => {
                self.filled_dict(&args[0], &args[1], &value.ty)
            }

            ExprKind::Feed { of, items, method } => self.feed(of, items, *method),
            ExprKind::Spread(parts) => self.expanded(parts, &value.ty),
            ExprKind::Options { parts, reserved } => self.options(parts, reserved, &value.ty),
            ExprKind::Test(test) => self.tested(test),
            ExprKind::Sort(sort) => self.sorted(sort, false),
            ExprKind::Sorted(sort) => self.sorted(sort, true),
            ExprKind::Best(sort) => self.best(sort),
            _ => return None,
        })
    }

    /// An expansion reads each collection before evaluating the following part. What is written out goes in one
    /// by one, and what stands first is what the new list begins with.
    fn expanded(&mut self, parts: &[Expr], ty: &Type) -> Slot {
        let written = |part: &&Expr| matches!(part.kind, ExprKind::List(_));
        let first = parts.iter().take_while(written).count();
        let (first, others) = parts.split_at(first);

        let items = first.iter().flat_map(items_of).map(|item| self.value(item));
        let (begins, add, single) = match ty {
            Type::List(_) => (Make::List(items.collect()), Method::Extend, Method::Append),
            Type::Set(_) => (Make::Set(items.collect()), Method::Update, Method::Add),
            Type::Dict(..) => (Make::Dict(Vec::new()), Method::Update, Method::Update),
            _ => return self.misses("this expansion"),
        };

        let into = self.make(begins, ty.clone());
        for part in others {
            if written(&part) {
                for item in items_of(part) {
                    let args = vec![into, self.value(item)];
                    self.push(Step::Call { into: None, does: Does::Part(single), args });
                }
                continue;
            }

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

    /// A method applied incrementally. Each change finishes before the next item is requested.
    fn feed(&mut self, of: &Expr, items: &Expr, method: Method) -> Slot {
        let receiver = self.value(of);
        let receiver = self.still(receiver);
        match &items.kind {
            ExprKind::DictComprehension(made) => {
                self.each(&made.each, &mut |writer, _| {
                    let key = writer.value(&made.key);
                    let from = writer.value(&made.value);
                    let place = Place { root: receiver, path: vec![Link::Key(key)] };
                    writer.push(Step::Put { place, from });
                });
            }

            ExprKind::Comprehension(made) if method == Method::Join => {
                return self.joined(receiver, made);
            }

            ExprKind::Comprehension(made) => {
                let add = if method == Method::Extend { Method::Append } else { Method::Add };
                self.each(&made.each, &mut |writer, _| {
                    let item = writer.value(&made.element);
                    let args = vec![receiver, item];
                    writer.push(Step::Call { into: None, does: Does::Part(add), args });
                });
            }
            _ => return self.misses("this iterator argument"),
        }
        receiver
    }

    /// String pieces and their separator, with none before the first piece.
    fn joined(&mut self, separator: Slot, made: &Comprehension) -> Slot {
        let into = self.changing(Type::Str);
        let empty = self.make(Make::Text(String::new()), Type::Str);
        self.name(into, empty);
        let more = self.changing(Type::Bool);
        let first = self.bool(false);
        self.name(more, first);

        self.each(&made.each, &mut |writer, _| {
            let item = writer.value(&made.element);
            let yes = writer.block(|writer| {
                let text = writer.call(Does::Join, vec![into, separator], Type::Str);
                writer.put(into, text);
            });
            let no = writer.block(|writer| {
                let next = writer.bool(true);
                writer.put(more, next);
            });
            writer.push(Step::Choose { on: more, yes, no });

            let text = writer.call(Does::Join, vec![into, item], Type::Str);
            writer.put(into, text);
        });
        into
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

/// A checked literal that fits its destination needs no conversion step. A `usize` must also
/// fit on a 32-bit target. A `Limit` already has its storage width.
pub(super) fn literal_kind(value: &Expr) -> &ExprKind {
    let (Type::Sized(size), ExprKind::Narrowed(inner)) = (&value.ty, &value.kind) else {
        return &value.kind;
    };
    let fits = match inner.kind {
        ExprKind::Int(n) => {
            let portable = *size != Size::Usize || u32::try_from(n).is_ok();
            !size.is_float() && size.holds(n) && portable
        }
        ExprKind::Float(n) => *size == Size::F32 && n.is_finite() && size.holds_float(n),
        _ => false,
    };

    if fits {
        &inner.kind
    } else {
        &value.kind
    }
}

/// The items of a list that is written out.
fn items_of(list: &Expr) -> &[Expr] {
    match &list.kind {
        ExprKind::List(items) => items,
        _ => &[],
    }
}
