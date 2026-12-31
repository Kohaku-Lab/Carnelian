//! Values that are taken apart when they are made in some way.

use crate::form::plain::variables::How;
use crate::form::plain::Plain;
use crate::form::rust::{Arm, Expr, StmtKind};
use crate::homes::Home;
use crate::layout::{name, type_name, variant_name};
use crate::program::Variant;
use crate::steps::{Line, Shape, Slot};

impl<'a> Plain<'a> {
    /// The parts of a value that is made like `shape`, or the lines for one that is not.
    pub fn open(
        &mut self,
        line: &Line,
        shape: &Shape,
        parts: &[Option<Slot>],
        no: &'a [Line],
    ) -> Vec<StmtKind> {
        let subject = self.subject(line);
        let is_only = self.is_only(shape);
        let given: Vec<Slot> = parts.iter().flatten().copied().collect();

        if given.is_empty() {
            if is_only {
                return Vec::new();
            }
            let pattern = self.pattern(shape, &vec![None; parts.len()]);
            let value = Box::new(subject);
            let condition = Expr::Not(Box::new(Expr::Matches { value, pattern }));
            let body = self.lines(no);
            return vec![StmtKind::If { condition, body, otherwise: Vec::new() }];
        }

        if let Some(line) = self.opens_some(line, shape, &given, no) {
            return vec![line];
        }

        // Each part has a name of its own first, which only stands in the pattern.
        let inner: Vec<Option<String>> =
            parts.iter().map(|part| part.map(|part| format!("part{part}"))).collect();
        let pattern = self.pattern(shape, &inner);

        let values = given.iter().map(|part| {
            let found = Expr::Name(format!("part{part}"));
            let found =
                if self.is_boxed(shape, *part) { found.deref().deref().borrow() } else { found };
            self.part(*part, found)
        });
        let mut values: Vec<Expr> = values.collect();
        let value = if values.len() == 1 { values.remove(0) } else { Expr::Tuple(values) };

        let takes = Some(self.takes(&given));
        let mut arms = vec![Arm { pattern, guard: None, body: self.last(value) }];
        if !is_only {
            arms.push(Arm { pattern: "_".to_owned(), guard: None, body: self.lines(no) });
        }
        vec![StmtKind::Match { takes, subject, arms, at: None }]
    }

    /// The one part of an `Option`, where it can have its name right in the pattern.
    fn opens_some(
        &mut self,
        line: &Line,
        shape: &Shape,
        given: &[Slot],
        no: &'a [Line],
    ) -> Option<StmtKind> {
        let (Shape::Some, &[part]) = (shape, given) else { return None };
        if !self.begins.begins_with(part, How::First) {
            return None;
        }

        // A small value is copied out, and a view leads into the option.
        let (slot, _) = self.homes.held[line.number][0];
        let value = match self.homes.kinds[part] {
            _ if self.body.slots[slot].is_own && self.body.slots[part].is_own => self.name(slot),
            Home::View(_) => self.subject(line),
            Home::Value if self.body.slots[slot].ty.is_plain() => self.name(slot),
            _ => return None,
        };
        let word = if self.changing[part] { "mut " } else { "" };
        let name = format!("{word}{}", self.names.of(part));
        Some(StmtKind::LetSome { name, value, otherwise: self.lines(no) })
    }

    /// A reference to the value, so that its parts are references too.
    fn subject(&mut self, line: &Line) -> Expr {
        let (slot, _) = self.homes.held[line.number][0];
        let is_itself =
            self.body.slots[slot].ty.is_plain() && self.homes.kinds[slot] == Home::Value;
        let given = self.given(line, 0);
        if is_itself {
            given.borrow()
        } else {
            given
        }
    }

    /// Whether a part of one of an enum is of the same enum, and stands in a box there.
    fn is_boxed(&self, shape: &Shape, part: Slot) -> bool {
        let ty = &self.body.slots[part].ty;
        matches!(shape, Shape::Variant { of, .. } if crate::layout::boxed(of, ty))
    }

    /// The variants of an enum of the program.
    fn variants(&self, of: &str) -> &'a [Variant] {
        let mut all = self.program.enums.iter().chain(&self.program.other_enums);
        all.find(|one| one.name == of).map_or(&[], |one| &one.variants)
    }

    /// Whether every value of the type is made like this.
    fn is_only(&self, shape: &Shape) -> bool {
        matches!(shape, Shape::Variant { of, .. } if self.variants(of).len() == 1)
    }

    /// The pattern of a shape, with a name for each part that is needed.
    fn pattern(&self, shape: &Shape, parts: &[Option<String>]) -> String {
        let or_any = |part: &Option<String>| part.clone().unwrap_or_else(|| "_".to_owned());
        let (of, which) = match shape {
            Shape::Some => {
                return format!("Some({})", parts.first().map_or("_".to_owned(), or_any))
            }
            Shape::Variant { of, name } => (of, name),
        };

        let head = format!("{}::{}", type_name(of), variant_name(which));
        let variant = self.variants(of).iter().find(|one| one.name == *which);
        let fields = variant.map_or(&[][..], |one| &one.parts);
        if fields.is_empty() && parts.is_empty() {
            return head;
        }

        // Parts without a name in the program have their places.
        if fields.first().is_none_or(|field| field.name == "0") {
            return format!("{head}({})", parts.iter().map(or_any).collect::<Vec<_>>().join(", "));
        }
        let named = fields.iter().zip(parts).filter_map(|(field, part)| {
            part.as_ref().map(|part| format!("{}: {part}", name(&field.name)))
        });
        let mut all: Vec<String> = named.collect();
        if all.len() < fields.len() {
            all.push("..".to_owned());
        }
        format!("{head} {{ {} }}", all.join(", "))
    }
}
