//! The types a receiver or an argument chooses through a trait's associated types.

use crate::check::checker::Checker;
use crate::check::crates::generics::{marked, unmarked};
use crate::check::crates::traits::{fits, with_types, DEEP};
use crate::check::declarations::Choice;
use crate::check::near::stored_type;
use crate::diagnostics::Kind;
use crate::imports::{Equality, Open, Shape};
use crate::source::Span;
use crate::types::{Chosen, Type};

impl Checker {
    /// The output of an owned addition or subtraction on two crate values.
    pub fn rust_sum(&self, op: crate::program::Op, left: &Type, right: &Type) -> Option<Type> {
        let path = match op {
            crate::program::Op::Add => "std::ops::Add",
            crate::program::Op::Subtract => "std::ops::Sub",
            _ => return None,
        };
        let rules = self.all_apis().flat_map(|api| &api.impls).filter(|r| r.of == path);

        for rule in rules {
            let Some(rhs) = rule.item.as_ref() else { continue };
            let Some(output @ Shape::Type(..)) = rule.associated.get("Output") else { continue };
            let mut chosen = Chosen::new();
            if !fits(&rule.target, left, &mut chosen) || !fits(rhs, right, &mut chosen) {
                continue;
            }

            if self.resolve_bounds(&rule.open, &mut chosen, DEEP).is_err()
                || !self.meets(&rule.open, &chosen, DEEP)
            {
                continue;
            }
            let ty = self.type_of_shape(output, &chosen)?;
            if ty.foreign_in(|one| one.borrows).is_none() {
                return Some(ty);
            }
        }
        None
    }

    /// What an argument's trait tells the call about its remaining parameters.
    pub fn infer_associated(&mut self, choice: &mut Choice, span: Span) {
        if choice.equations.is_empty() {
            return;
        }
        let mut chosen = unmarked(&choice.chosen);
        if let Err(why) = self.resolve_bounds(&choice.equations, &mut chosen, DEEP) {
            self.wrong(Kind::Type, span, why);
        }
        choice.chosen.extend(chosen.into_iter().map(|(name, ty)| (marked(&name), ty)));
    }

    /// Solves the equalities of all known parameters, including those learned from another equality.
    pub(super) fn resolve_bounds(
        &self,
        open: &[Open],
        chosen: &mut Chosen,
        depth: usize,
    ) -> Result<(), String> {
        loop {
            let before = chosen.len();
            for param in open.iter().filter(|p| !p.equalities.is_empty()) {
                let Some(ty) = chosen.get(&param.name).cloned() else { continue };
                if ty == Type::Broken {
                    continue;
                }

                for eq in &param.equalities {
                    let made = self.associated(&ty, eq, depth);
                    if !made.is_some_and(|actual| fits(&eq.shape, &actual, chosen)) {
                        let path = format!("{}::{}", eq.owner, eq.name);
                        return Err(format!("{ty} does not have the required `{path}`"));
                    }
                }
            }
            if before == chosen.len() {
                return Ok(());
            }
        }
    }

    /// The exact type named by the implementation of the declaring trait.
    fn associated(&self, ty: &Type, eq: &Equality, depth: usize) -> Option<Type> {
        if depth == 0 {
            return None;
        }
        let (rule, chosen) = self.rule_for(ty, &eq.owner, depth)?;
        let item = match (eq.owner.as_str(), eq.name.as_str()) {
            ("std::iter::Iterator" | "std::iter::IntoIterator", "Item")
            | ("std::ops::Deref", "Target") => rule.item.as_ref()?,
            _ => rule.associated.get(&eq.name)?,
        };

        if let Shape::Open(name) = item {
            return chosen.get(name).cloned();
        }
        let resolved = with_types(item, &chosen);
        stored_type(&resolved, &Default::default()).or_else(|| match resolved {
            Shape::Type(..) => self.type_of_shape(&resolved, &Chosen::new()),
            _ => None,
        })
    }
}
