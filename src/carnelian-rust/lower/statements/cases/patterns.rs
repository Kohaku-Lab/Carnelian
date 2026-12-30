//! The pattern for a case.

use std::collections::HashSet;

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Sign};
use crate::lower::names::{name, type_name, variant_name};
use crate::lower::statements::in_tuple;
use crate::lower::values::Rep;
use crate::program::{Case, Comparison, VarId};
use crate::types::Type;

/// How the value of a `match` is given to its patterns.
#[derive(Clone, Copy, PartialEq)]
pub enum By {
    /// The value itself, which is small.
    Value,
    Reference,
    /// A reference that can change it.
    Change,
}

/// What is known while a pattern is written.
pub struct Pattern<'a> {
    pub by: By,
    /// The variables that the lines of the case look at.
    pub used: &'a HashSet<VarId>,
    /// What has to hold besides, because no pattern of Rust can say it.
    pub tests: Vec<Expr>,
    /// The variables for values that stand on their own inside of others.
    pub boxed: Vec<VarId>,
    /// The selected sides of alternatives that need different Rust guards.
    pub choices: Vec<(usize, usize)>,
    pub depth: usize,
}

/// Whether a side has a byte pattern, including one inside a tuple or variant.
fn has_bytes(case: &Case) -> bool {
    matches!(case, Case::Bytes(_)) || case.children().into_iter().any(has_bytes)
}

impl Pattern<'_> {
    /// Select the next combination of sides, from the innermost alternative outwards.
    pub fn advance(&mut self) -> bool {
        self.depth = 0;
        while let Some((side, count)) = self.choices.last_mut() {
            *side += 1;
            if *side < *count {
                return true;
            }
            self.choices.pop();
        }
        false
    }
}

impl Lowerer<'_> {
    /// The pattern for a case. With `is_outside` a text can stand in it, because Rust has it as `&str`.
    pub fn pattern(&mut self, case: &Case, found: &mut Pattern, is_outside: bool) -> String {
        match case {
            Case::Any => "_".to_owned(),
            Case::Name(var) => self.captured(*var, found, is_outside),
            Case::Int(number) => number.to_string(),
            Case::Float(number) => format!("{number:?}"),
            Case::Bool(one) => one.to_string(),
            Case::Nothing => "None".to_owned(),
            Case::Some(inner) => format!("Some({})", self.pattern(inner, found, is_outside)),

            Case::Text(text) if is_outside => format!("{text:?}"),
            Case::Bytes(bytes) if is_outside => format!("b\"{}\"", bytes.escape_ascii()),
            Case::Text(_) | Case::Bytes(_) => self.slice_pattern(&[case], found),

            _ => self.pattern_inside(case, found, is_outside),
        }
    }

    /// The pattern for a case that is made of others.
    fn pattern_inside(&mut self, case: &Case, found: &mut Pattern, is_outside: bool) -> String {
        match case {
            Case::Tuple(parts) => {
                in_tuple(parts.iter().map(|one| self.pattern(one, found, false)).collect())
            }
            Case::Wrapped { path, parts, .. } => {
                let fields = parts.iter().map(|one| self.pattern(one, found, false));
                format!("{}({})", type_name(path), fields.collect::<Vec<_>>().join(", "))
            }

            Case::Variant { of, name, parts } => self.variant_pattern(of, name, parts, found),
            Case::List { before, rest, after } => {
                let mut all: Vec<String> =
                    before.iter().map(|one| self.pattern(one, found, false)).collect();
                all.extend(rest.map(|rest| self.rest(rest, found)));
                all.extend(after.iter().map(|one| self.pattern(one, found, false)));
                format!("[{}]", all.join(", "))
            }

            Case::Either(all) => {
                if let Some((optional, items)) = Case::slices(all) {
                    if is_outside {
                        let sides = all.iter().map(|one| self.pattern(one, found, true));
                        return sides.collect::<Vec<_>>().join(" | ");
                    }
                    let name = self.slice_pattern(&items, found);
                    return if optional { format!("Some({name})") } else { name };
                }
                self.alternatives(all, found, |c, one, f| c.pattern(one, f, is_outside))
            }

            Case::As(inner, var) => self.pattern_as(inner, *var, found, is_outside),
            _ => unreachable!("only cases that are made of others come here"),
        }
    }

    /// A single binding and one test for all the literal choices at this position.
    fn slice_pattern(&mut self, items: &[&Case], found: &mut Pattern) -> String {
        let (word, method) = match items[0] {
            Case::Bytes(_) => ("bytes", "as_slice"),
            _ => ("text", "as_str"),
        };
        let name = self.plan.fresh(word);
        let value = Expr::name(&name).method(method, vec![]);
        let equal = Sign::Comparison(Comparison::Equal);

        let test = match items {
            [Case::Text(one)] => Expr::binary(value, equal, Expr::Text(one.clone())),
            [Case::Bytes(one)] => Expr::binary(value, equal, Expr::Bytes(one.clone())),
            _ => {
                let patterns = items.iter().map(|one| self.pattern(one, found, true));
                let pattern = patterns.collect::<Vec<_>>().join(" | ");
                Expr::Matches { value: Box::new(value), pattern }
            }
        };
        found.tests.push(test);
        name
    }

    /// Separate sides whose byte tests bind different parts of the subject.
    pub(super) fn alternatives(
        &mut self,
        all: &[Case],
        found: &mut Pattern,
        lower: impl Fn(&mut Self, &Case, &mut Pattern) -> String,
    ) -> String {
        if all.iter().any(has_bytes) {
            let at = found.depth;
            if at == found.choices.len() {
                found.choices.push((0, all.len()));
            }
            found.depth += 1;
            return lower(self, &all[found.choices[at].0], found);
        }

        let sides = all.iter().map(|one| lower(self, one, found));
        sides.collect::<Vec<String>>().join(" | ")
    }

    /// `Shape::Circle { radius: pattern }`.
    fn variant_pattern(
        &mut self,
        of: &str,
        which: &str,
        parts: &[Case],
        found: &mut Pattern,
    ) -> String {
        let head = format!("{}::{}", type_name(of), variant_name(which));
        let fields = self.variants.get(&(of.to_owned(), which.to_owned())).cloned();
        let fields = fields.unwrap_or_default();
        if let [field] = fields.as_slice() {
            if let ("0", Type::Class(class, _)) = (field.name.as_str(), &field.ty) {
                let record = self.record_pattern(class, parts, found);
                return format!("{head}({record})");
            }
        }

        // The parts of a tuple have numbers.
        let is_tuple = fields.first().is_some_and(|field| field.name == "0");
        let mut all = Vec::new();
        for (field, case) in fields.iter().zip(parts) {
            let is_boxed = matches!(&field.ty, Type::Enum(one) if one.name == of);
            if is_boxed {
                found.boxed.extend(case.vars().into_iter().filter(|var| found.used.contains(var)));
            }

            let (name, pattern) = (name(&field.name), self.pattern(case, found, false));
            if is_tuple {
                all.push(pattern);
                continue;
            }
            match pattern.as_str() {
                "_" => {}
                same if same == name => all.push(name),
                pattern => all.push(format!("{name}: {pattern}")),
            }
        }

        if all.len() < fields.len() {
            all.push("..".to_owned());
        }
        match fields.is_empty() {
            true => head,
            false if is_tuple => format!("{head}({})", all.join(", ")),
            false => format!("{head} {{ {} }}", all.join(", ")),
        }
    }

    /// The fields requested by a class pattern inside a union.
    fn record_pattern(&mut self, class: &str, parts: &[Case], found: &mut Pattern) -> String {
        let mut all = Vec::new();
        for (at, case) in parts.iter().enumerate() {
            let field = name(&self.field_names[class][at]);
            let pattern = self.pattern(case, found, false);
            match pattern.as_str() {
                "_" => {}
                same if same == field => all.push(field),
                _ => all.push(format!("{field}: {pattern}")),
            }
        }

        if all.is_empty() {
            return "_".to_owned();
        }
        if all.len() < parts.len() {
            all.push("..".to_owned());
        }
        format!("{} {{ {} }}", type_name(class), all.join(", "))
    }

    /// `name @ pattern`.
    fn pattern_as(
        &mut self,
        inner: &Case,
        var: VarId,
        found: &mut Pattern,
        is_outside: bool,
    ) -> String {
        let name = self.captured(var, found, is_outside);
        let pattern = self.pattern(inner, found, is_outside);

        match (name.as_str(), inner) {
            ("_", _) => pattern,
            (name, Case::Either(_)) if pattern.contains(" | ") => {
                format!("{name} @ ({pattern})")
            }
            (name, _) => format!("{name} @ {pattern}"),
        }
    }

    /// The pattern for a variable, which is held as the value is given.
    fn captured(&mut self, var: VarId, found: &Pattern, is_outside: bool) -> String {
        let ty = &self.types[var];
        let is_open = is_outside && ty.is_slice();

        self.reps[var] = match found.by {
            _ if ty.is_plain() => Rep::Plain,
            By::Change => Rep::MutRef,
            _ if is_outside && matches!(ty, Type::Maybe(_)) => Rep::Inside,
            _ if is_open => Rep::Slice,
            _ => Rep::Ref,
        };

        if !found.used.contains(&var) {
            return "_".to_owned();
        }
        if self.reps[var] == Rep::Plain && found.by != By::Value {
            self.derefs.insert(var);
        }
        self.plan.rust(var)
    }

    /// The pattern for the items that the others leave.
    fn rest(&mut self, var: Option<VarId>, found: &Pattern) -> String {
        match var.filter(|var| found.used.contains(var)) {
            Some(var) => {
                self.reps[var] = Rep::Slice;
                format!("{} @ ..", self.plan.rust(var))
            }
            None => "..".to_owned(),
        }
    }
}
