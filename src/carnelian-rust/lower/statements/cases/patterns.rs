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
            Case::Text(text) => {
                let name = self.plan.fresh("text");
                found.tests.push(is_text(&name, &[text]));
                name
            }

            Case::Bytes(bytes) if is_outside => format!("b\"{}\"", bytes.escape_ascii()),
            Case::Bytes(bytes) => {
                let name = self.plan.fresh("bytes");
                let left = Expr::name(&name).method("as_slice", vec![]);
                let equal = Sign::Comparison(Comparison::Equal);
                found.tests.push(Expr::binary(left, equal, Expr::Bytes(bytes.clone())));
                name
            }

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

            Case::Either(all) => match Case::texts(all).filter(|_| !is_outside) {
                Some((may_be_none, texts)) => {
                    let name = self.plan.fresh("text");
                    found.tests.push(is_text(&name, &texts));
                    if may_be_none {
                        format!("Some({name})")
                    } else {
                        name
                    }
                }

                None => {
                    let sides = all.iter().map(|one| self.pattern(one, found, is_outside));
                    sides.collect::<Vec<String>>().join(" | ")
                }
            },

            Case::As(inner, var) => self.pattern_as(inner, *var, found, is_outside),
            _ => unreachable!("only cases that are made of others come here"),
        }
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

/// `name == text`, or whether it is one of several.
fn is_text(name: &str, texts: &[&String]) -> Expr {
    let name = Expr::name(name).method("as_str", vec![]);
    match texts {
        [text] => {
            Expr::binary(name, Sign::Comparison(Comparison::Equal), Expr::Text((*text).clone()))
        }
        _ => {
            let texts: Vec<String> = texts.iter().map(|text| format!("{text:?}")).collect();
            Expr::Matches { value: Box::new(name), pattern: texts.join(" | ") }
        }
    }
}
