//! Steps without lines of their own: one thing is made, named, put somewhere, or done.
//!
//! - `given`: how a thing goes to a step, and how what comes of one is kept
//! - `leaving`: things that leave their only pointer
//! - `making`: new things
//! - `items`: names for things that stand right inside of others
//! - `places`: names for what is at a place, and new things for it
//! - `calls`: the functions of the program, and everything else that is done
//! - `template`: the Rust that a contract has for an operation
//! - `operations`: the words in it that depend on the types
//! - `crates`: calls of a crate

mod calls;
mod crates;
mod given;
mod items;
mod leaving;
mod making;
mod operations;
mod places;
mod template;

use crate::form::plain::Plain;
use crate::form::rust::{Expr, StmtKind};
use crate::homes::doubles;
use crate::steps::{Does, Line, Slot, Step};
use crate::types::Type;

impl Plain<'_> {
    /// Whether a call would have something in two places that stands in one alone.
    fn doubles(&self, into: Option<Slot>, does: &Does, args: &[Slot]) -> bool {
        let takes = |name: &str, at: usize| {
            self.program.takes_anywhere(name, at, &self.body.slots[args[at]].ty)
        };
        doubles(self.body, &self.homes.guests, &takes, (into, does, args))
    }

    /// The Rust of such a step.
    pub fn single(&mut self, line: &Line) -> Vec<StmtKind> {
        if let Some(update) = self.updates.at(line.number) {
            return self.update(line, update);
        }

        match &line.step {
            Step::Make { into, what } => {
                let value = self.makes(line, *into, what);
                vec![self.fill(*into, value)]
            }
            Step::Name { into, place } => vec![self.names_place(line, *into, place)],
            Step::Put { place, .. } => self.puts(line, place),

            Step::Call { into: None, does: Does::HandsOver, .. } => {
                vec![StmtKind::Value(Expr::call("std::mem::drop", self.given(line, 0)))]
            }

            // Only a name that something knows of keeps that from moving.
            Step::Call { does: Does::LetGo, args, .. } => {
                let is_item = self.homes.kinds[args[0]] == crate::homes::Home::Item;
                let drops = is_item.then(|| Expr::call("drop", self.name(args[0])));
                drops.map(StmtKind::Value).into_iter().collect()
            }

            Step::Call { into, does, args } if self.doubles(*into, does, args) => {
                vec![StmtKind::Value(self.no_rust("this with things that stand right in a list"))]
            }

            Step::Call { into, .. } => self.call_result(line, into),
            _ => vec![StmtKind::Value(self.no_rust("this step"))],
        }
    }

    /// The result of a call in the form used by its consumer.
    fn call_result(&mut self, line: &Line, into: &Option<Slot>) -> Vec<StmtKind> {
        let value = self.made(line);
        if let Some(slot) = into.filter(|_| self.sources.windows.contains(&line.number)) {
            let name = self.names.of(slot).to_owned();
            return vec![StmtKind::Let { name, mutable: false, ty: None, value: Some(value) }];
        }

        let unit = |slot: &usize| {
            self.body.slots[*slot].ty == Type::None
                && self.body.slots[*slot].kind == crate::steps::Kind::Value
        };

        vec![match into {
            // Nothing comes of it, and somebody may still name that.
            Some(into) if unit(into) => {
                let call = StmtKind::Value(value);
                return match self.unread[*into] {
                    true => vec![call],
                    false => vec![call, self.fill(*into, Expr::Unit)],
                };
            }

            Some(into) => {
                let value = self.kept(*into, value);
                self.fill(*into, value)
            }
            None => StmtKind::Value(value),
        }]
    }
}
