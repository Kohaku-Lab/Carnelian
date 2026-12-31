//! Destinations that carry a value across a common cleanup.

use crate::form::rust::{Expr, StmtKind};
use crate::program::{FileCall, RustName};
use crate::steps::{ends, Does, Line, Make, Slot, Step, Way};

/// The different ways out of one block, including reaching its end.
#[derive(Clone, Debug)]
pub struct Exits {
    pub routes: Vec<(Way, Option<Slot>)>,
    pub through: bool,
    pub label: String,
    name: String,
}

impl Exits {
    /// The places the body of a writer can go, each with its payload.
    pub fn of(
        way: usize,
        body: &[Line],
        closes: &[Line],
        errors: impl Fn(Slot) -> Vec<String>,
    ) -> Option<Self> {
        let Step::Try { does: Does::Crate(call), .. } = &closes.last()?.step else {
            return None;
        };

        if !matches!(call.name, RustName::OfFile(FileCall::Close)) {
            return None;
        }

        let mut exits = Self {
            routes: Vec::new(),
            through: !ends(body),
            label: format!("close{way}"),
            name: format!("After{way}"),
        };
        exits.collect(body, &mut Vec::new())?;

        let mut error = None;
        for &(to, slot) in &exits.routes {
            if matches!(to, Way::Failed(_)) {
                let types = errors(slot?);
                if types.len() != 1 || *error.get_or_insert((to, types.clone())) != (to, types) {
                    return None;
                }
            } else if exits.through {
                return None;
            }
        }

        let mut destinations = Vec::new();
        for &(way, slot) in &exits.routes {
            if !destinations.iter().any(|&(to, _)| to == way) {
                destinations.push((way, slot));
            }
        }
        exits.routes = destinations;
        (exits.routes.len() + usize::from(exits.through) > 1).then_some(exits)
    }

    /// Only leaves that cross this scope count. An inner scope handles its own exits.
    fn collect(&mut self, lines: &[Line], loops: &mut Vec<usize>) -> Option<()> {
        for line in lines {
            match &line.step {
                Step::Batch { .. }
                | Step::Together(_)
                | Step::Catch { .. }
                | Step::Scope { .. }
                | Step::Rust(_) => return None,

                Step::Make { what: Make::Closure { .. }, .. } => continue,
                Step::Loop { way, body } => {
                    loops.push(*way);
                    self.collect(body, loops)?;
                    loops.pop();
                }

                Step::Leave { to, with } => {
                    match to {
                        Way::Cancelled => return None,
                        Way::Stop | Way::Never => continue,
                        Way::Again(n) | Way::Behind(n) if loops.contains(n) => continue,
                        _ => {}
                    }
                    if !self.routes.contains(&(*to, *with)) {
                        self.routes.push((*to, *with));
                    }
                }

                step => {
                    for block in step.below() {
                        self.collect(block, loops)?;
                    }
                }
            }
        }
        Some(())
    }

    /// The payload type of each route is inferred from the exit that takes it.
    pub fn declaration(&self) -> Option<StmtKind> {
        if self.through {
            return None;
        }
        let types: Vec<_> = (0..self.routes.len()).map(|i| format!("T{i}")).collect();
        let name = format!("{}<{}>", self.name, types.join(", "));
        let cases = types.into_iter().enumerate().map(|(i, ty)| (self.case(i), ty)).collect();
        Some(StmtKind::OneOf { name, cases, is_read: true })
    }

    /// A route's name in its declaration.
    fn case(&self, i: usize) -> String {
        match self.routes[i].0 {
            Way::Caller => "Return",
            Way::Failed(_) => "Error",
            Way::Again(_) => "Continue",
            _ => "Break",
        }
        .to_owned()
    }

    /// The constructor on the way out, and the matching pattern after cleanup.
    pub fn path(&self, i: usize) -> String {
        if self.through {
            "Some".into()
        } else {
            format!("{}::{}", self.name, self.case(i))
        }
    }

    /// The value of the block before its common cleanup.
    pub fn leave(&self, to: Way, value: &Option<Expr>) -> Option<StmtKind> {
        let at = self.routes.iter().position(|one| one.0 == to)?;
        let payload = Expr::call(&self.path(at), value.clone().unwrap_or(Expr::Unit));
        let value = Some(Box::new(payload));
        Some(StmtKind::Value(Expr::Leave { label: self.label.clone(), value }))
    }
}
