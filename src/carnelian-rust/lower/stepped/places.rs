//! New things, names for what is there, and new values for a place.

use crate::lower::forms::{Arm, Expr, Helper, Stmt, StmtKind};
use crate::lower::names::{field_name, name, type_name, variant_name};
use crate::lower::stepped::{is_shared, no_rust, shared, Stepped};
use crate::program::{self, ConstRef, ExprKind};
use crate::steps::{Line, Link, Make, Place, Shape, Slot};
use crate::types::Type;

impl<'s> Stepped<'s, '_> {
    /// Something new in a slot. Nothing happens when nobody looks at it.
    pub fn make(&mut self, into: Slot, what: &Make) -> StmtKind {
        if let Make::Object { class, fields } = what {
            let made = self.object(class, fields);
            return self.first(into, made, false);
        }
        let Some(kind) = self.kind_of(what) else {
            return StmtKind::Value(no_rust(&format!("{what:?}")));
        };
        let ty = self.body.slots[into].ty.clone();
        let value = program::Expr { kind, ty: ty.clone(), span: self.span };

        let made = match (what, &ty) {
            (Make::Nothing, Type::None) => Expr::Unit,
            _ => self.low.owned(&value),
        };
        let made = if is_shared(&ty) { shared(made) } else { made };
        self.first(into, made, true)
    }

    /// An object of a class in its `__init__`.
    fn object(&mut self, class: &str, fields: &[Slot]) -> Expr {
        let names = self.low.field_names.get(class).cloned().unwrap_or_default();
        let is_error = self.low.errors.contains(class);
        let fields: Vec<(String, Expr)> = names
            .iter()
            .zip(fields)
            .map(|(name, slot)| (field_name(name, is_error), self.kept(*slot)))
            .collect();

        match is_error {
            true => Expr::Record { name: "Self".to_owned(), fields },
            false => {
                let name = format!("{}Data", type_name(class));
                Expr::call("Self", shared(Expr::Record { name, fields }))
            }
        }
    }

    /// The value of the program that something new stands for.
    fn kind_of(&self, what: &Make) -> Option<ExprKind> {
        Some(match what {
            Make::Int(number) => ExprKind::Int(*number),
            Make::BigInt(digits, base) => ExprKind::BigInt(digits.clone(), *base),
            Make::Float(number) => ExprKind::Float(*number),
            Make::Bool(value) => ExprKind::Bool(*value),
            Make::Text(text) => ExprKind::Text(text.clone()),
            Make::Bytes(all) => ExprKind::Bytes(all.clone()),
            Make::Nothing => ExprKind::Nothing,

            Make::Const { of: None, name, lazy } => {
                ExprKind::Const(ConstRef { name: name.clone(), lazy: *lazy })
            }
            Make::Const { of: Some(of), name, lazy } => {
                ExprKind::ClassConst { of: of.clone(), name: name.clone(), lazy: *lazy }
            }

            Make::Some(one) => ExprKind::Some(Box::new(self.local(*one))),
            Make::Tuple(all) => ExprKind::Tuple(self.locals(all)),
            Make::List(all) => ExprKind::List(self.locals(all)),
            Make::Set(all) => ExprKind::Set(self.locals(all)),
            Make::Dict(all) => {
                let entry = |(key, value): &(Slot, Slot)| (self.local(*key), self.local(*value));
                ExprKind::Dict(all.iter().map(entry).collect())
            }

            Make::Variant { of, name, parts } => {
                ExprKind::Variant { of: of.clone(), name: name.clone(), args: self.locals(parts) }
            }
            Make::Object { .. } | Make::Closure { .. } => return None,
        })
    }

    /// A name for what is at a place. One for all of a slot that never changes is no line at all.
    pub fn names(&mut self, into: Slot, place: &Place) -> Vec<StmtKind> {
        if place.path.is_empty() {
            if self.slots.of(into) == self.slots.of(place.root) {
                return Vec::new();
            }
            let value = self.kept(place.root);
            return vec![self.first(into, value, false)];
        }

        let ty = self.body.slots[into].ty.clone();
        let made = match place.path.split_last() {
            // Somebody else may have taken it away since the program asked.
            Some((Link::Known, before)) => {
                let before = Place { root: place.root, path: before.to_vec() };
                let maybe = Type::Maybe(Box::new(ty.clone()));
                let value = if before.path.is_empty() {
                    self.local(place.root)
                } else {
                    self.at(&before, &maybe)
                };

                let args = vec![self.low.line(self.span)];
                let value_there = self.low.owned(&value);
                let nothing = Box::new(self.low.help(Helper::Nothing, args));
                let otherwise = Expr::Closure { params: Vec::new(), value: nothing };
                value_there.method("unwrap_or_else", vec![otherwise])
            }

            _ => {
                let value = self.at(place, &ty);
                self.low.owned(&value)
            }
        };
        vec![self.first(into, made, false)]
    }

    /// A place as a value of the program.
    fn at(&self, place: &Place, ty: &Type) -> program::Expr {
        let mut value = self.local(place.root);
        for (step, link) in place.path.iter().enumerate() {
            let of = Box::new(value.clone());
            let kind = match link {
                Link::Field(name) => ExprKind::Field { of, name: name.clone() },
                Link::Part(at) => ExprKind::Part { of, at: *at },
                Link::Item(at) => ExprKind::Index { of, at: Box::new(self.local(*at)) },
                Link::Key(key) => ExprKind::Entry { of, key: Box::new(self.local(*key)) },
                Link::Known => ExprKind::Known(of),
            };

            let is_last = step + 1 == place.path.len();
            let inner = if is_last { ty.clone() } else { inside(&value.ty, link) };
            value = program::Expr { kind, ty: inner, span: self.span };
        }
        value
    }

    /// Lets a place be what is in a slot.
    pub fn put(&mut self, place: &Place, from: Slot) -> StmtKind {
        let value = self.kept(from);
        let Some(last) = place.path.last() else {
            return StmtKind::Assign { place: Expr::Name(self.name(place.root)), value };
        };
        if place.path.len() > 1 {
            return StmtKind::Value(no_rust("a new value further in"));
        }

        let of = Expr::Name(self.name(place.root)).method("borrow_mut", vec![]);
        match last {
            Link::Item(at) => {
                let of = Expr::BorrowMut(Box::new(of));
                let args = vec![of, Expr::Name(self.name(*at)), self.low.line(self.span)];
                let place = self.low.help(Helper::ItemMut, args).deref();
                StmtKind::Assign { place, value }
            }

            Link::Key(key) => {
                let key = self.kept(*key);
                StmtKind::Value(of.method("insert", vec![key, value]))
            }
            Link::Field(field) => {
                let name = self.low.field_of(&self.local(place.root), field);
                let place = Expr::Field { of: Box::new(of), name };
                StmtKind::Assign { place, value }
            }
            _ => StmtKind::Value(no_rust("a new value for a part")),
        }
    }

    /// The parts of a value that is made like `shape`, or the lines for one that is not.
    pub fn open(
        &mut self,
        on: Slot,
        shape: &Shape,
        parts: &[Option<Slot>],
        no: &'s [Line],
    ) -> Vec<StmtKind> {
        let otherwise = self.lines(no);

        let pattern = |inner: &[Option<String>]| self.pattern(shape, inner);
        let given: Vec<Slot> = parts.iter().flatten().copied().collect();
        if given.is_empty() {
            let value = Box::new(self.looked_at(on));
            let pattern = pattern(&vec![None; parts.len()]);
            let condition = Expr::Not(Box::new(Expr::Matches { value, pattern }));
            return vec![StmtKind::If { condition, body: otherwise, otherwise: Vec::new() }];
        }

        // Each part gets a name of its own first, which only stands in the pattern.
        let inner: Vec<Option<String>> =
            parts.iter().map(|part| part.map(|part| format!("part{part}"))).collect();
        let pattern = pattern(&inner);

        let values: Vec<Expr> = given
            .iter()
            .map(|part| {
                let one = Expr::Name(format!("part{part}"));
                match self.body.slots[*part].ty.is_plain() {
                    true => one.deref(),
                    false => one.method("clone", vec![]),
                }
            })
            .collect();

        let begins = |part: &Slot| self.slots.begins_here(self.slots.of(*part));
        let is_new = given.iter().all(begins);
        let names: Vec<String> = given
            .iter()
            .map(|part| {
                let changes = is_new && self.slots.changes(self.slots.of(*part));
                format!("{}{}", if changes { "mut " } else { "" }, self.name(*part))
            })
            .collect();

        let one_or_all = |mut all: Vec<Expr>| match all.len() {
            1 => all.remove(0),
            _ => Expr::Tuple(all),
        };
        let names =
            if names.len() == 1 { names[0].clone() } else { format!("({})", names.join(", ")) };
        let takes = Some(format!("{}{names} = ", if is_new { "let " } else { "" }));

        let last = Stmt { kind: StmtKind::Last(one_or_all(values)), span: self.span };
        let arm = |pattern, body| Arm { pattern, guard: None, body };
        let arms = vec![arm(pattern, vec![last]), arm("_".to_owned(), otherwise)];
        vec![StmtKind::Match { takes, subject: self.looked_at(on), arms, at: None }]
    }

    /// A reference to what is in a slot.
    pub fn looked_at(&self, slot: Slot) -> Expr {
        let name = Expr::Name(self.name(slot));
        let kept = &self.body.slots[self.slots.of(slot)];
        match kept.given.is_some() && !kept.ty.is_plain() {
            true => name,
            false => name.borrow(),
        }
    }

    /// The pattern of a shape, with a name for each part that is needed.
    fn pattern(&self, shape: &Shape, parts: &[Option<String>]) -> String {
        let (of, which) = match shape {
            Shape::Some => {
                let inner = parts.first().cloned().flatten();
                return format!("Some({})", inner.unwrap_or_else(|| "_".to_owned()));
            }
            Shape::Variant { of, name } => (of, name),
        };

        let head = format!("{}::{}", type_name(of), variant_name(which));
        let fields = self.low.variants.get(&(of.clone(), which.clone())).cloned();
        let fields = fields.unwrap_or_default();
        if fields.first().is_some_and(|field| field.name == "0") {
            let parts = parts.iter().map(|part| part.clone().unwrap_or_else(|| "_".to_owned()));
            return format!("{head}({})", parts.collect::<Vec<_>>().join(", "));
        }

        let named = fields.iter().zip(parts);
        let mut all: Vec<String> = named
            .filter_map(|(field, part)| {
                part.as_ref().map(|part| format!("{}: {part}", name(&field.name)))
            })
            .collect();

        if all.len() < fields.len() {
            all.push("..".to_owned());
        }
        match fields.is_empty() {
            true => head,
            false => format!("{head} {{ {} }}", all.join(", ")),
        }
    }
}

/// The type of what is one step inside of something.
fn inside(ty: &Type, link: &Link) -> Type {
    match (ty, link) {
        (Type::Maybe(inner), Link::Known) => (**inner).clone(),
        (Type::Tuple(parts), Link::Part(at)) => parts[*at].clone(),
        (Type::List(item), Link::Item(_)) => (**item).clone(),
        (Type::Dict(_, value), Link::Key(_)) => (**value).clone(),
        _ => Type::None,
    }
}
