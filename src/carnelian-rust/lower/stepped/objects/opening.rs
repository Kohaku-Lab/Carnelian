//! Values that are taken apart when they are made in some way.

use crate::lower::forms::{Arm, Expr, Stmt, StmtKind};
use crate::lower::names::{name, type_name, variant_name};
use crate::lower::stepped::{is_pointer, Stepped};
use crate::steps::{Line, Shape, Slot};

impl<'s> Stepped<'s, '_> {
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
            let value = Box::new(self.subject(on));
            let pattern = pattern(&vec![None; parts.len()]);
            let condition = Expr::Not(Box::new(Expr::Matches { value, pattern }));
            return vec![StmtKind::If { condition, body: otherwise, otherwise: Vec::new() }];
        }

        // Each part gets a name of its own first, which only stands in the pattern.
        let inner: Vec<Option<String>> =
            parts.iter().map(|part| part.map(|part| format!("part{part}"))).collect();
        let pattern = pattern(&inner);

        let mut values: Vec<Expr> = given.iter().map(|part| self.out_of(*part, shape)).collect();
        let value = if values.len() == 1 { values.remove(0) } else { Expr::Tuple(values) };
        let last = Stmt { kind: StmtKind::Last(value), span: self.span };

        let takes = Some(self.takes_several(&given));
        let arm = |pattern, body| Arm { pattern, guard: None, body };
        let arms = vec![arm(pattern, vec![last]), arm("_".to_owned(), otherwise)];
        vec![StmtKind::Match { takes, subject: self.subject(on), arms, at: None }]
    }

    /// The object whose variant the pattern tests.
    fn subject(&self, slot: Slot) -> Expr {
        if is_pointer(&self.body.slots[slot]) {
            Expr::Name(self.name(slot)).method("borrow", vec![]).deref().borrow()
        } else {
            self.looked_at(slot)
        }
    }

    /// A part as somebody keeps it, whose name in the pattern is a reference to it.
    fn out_of(&self, part: Slot, shape: &Shape) -> Expr {
        let one = Expr::Name(format!("part{part}"));
        let ty = &self.body.slots[part].ty;

        // One of an enum that is a part of one of the same enum stands in a box.
        let is_boxed = matches!(shape, Shape::Variant { of, .. } if ty.key() == Some(of));

        if matches!(shape, Shape::Variant { of, .. } if of.contains("::"))
            && crate::lower::stepped::is_shared(ty)
        {
            return Self::from_rust(ty, one.method("clone", vec![]));
        }

        match ty.is_plain() {
            _ if is_boxed => one.method("as_ref", vec![]).method("clone", vec![]),
            true => one.deref(),
            false => one.method("clone", vec![]),
        }
    }

    /// `let (a, b) = `, or without the `let` where one of them began before.
    fn takes_several(&self, slots: &[Slot]) -> String {
        let is_new = slots.iter().all(|slot| self.slots.begins_here(self.slots.of(*slot)));
        let names = slots.iter().map(|slot| {
            let changes = is_new && self.slots.changes(self.slots.of(*slot));
            format!("{}{}", if changes { "mut " } else { "" }, self.name(*slot))
        });

        let names: Vec<String> = names.collect();
        let word = if is_new { "let " } else { "" };
        match names.as_slice() {
            [one] => format!("{word}{one} = "),
            names => format!("{word}({}) = ", names.join(", ")),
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
