//! Destinations and payloads carried through one shared cleanup.

use crate::form::rust::{Expr, StmtKind};
use crate::program::Exit;
use crate::steps::{ends, Line, Make, Slot, Step, Way};

/// A continuation outside a scope. Its argument is the value computed before cleanup.
#[derive(Clone, Debug)]
pub struct Route {
    pub to: Way,
    pub slot: Option<Slot>,
    pub known: Option<String>,
    pub errors: Vec<String>,
    pub source: Option<String>,
}

impl Route {
    /// Whether the manager sees an actual error on this path.
    pub fn failed(&self) -> bool {
        matches!(self.to, Way::Failed(_) | Way::Cancelled)
    }

    /// The Rust type and the destination are the same, even for different occurrences.
    fn same(&self, other: &Self) -> bool {
        self.to == other.to
            && self.slot.is_some() == other.slot.is_some()
            && self.errors == other.errors
            && self.source == other.source
    }
}

/// The different ways out of one block, including reaching its end.
#[derive(Clone, Debug)]
pub struct Exits {
    pub routes: Vec<Route>,
    pub through: bool,
    pub direct: bool,
    pub label: String,
    pub left: String,
    name: String,
}

impl Exits {
    /// A body needs a join if it can reach its cleanup in more than one place.
    pub fn shared(body: &[Line], cooperative: bool) -> bool {
        count(body, &mut Vec::new(), cooperative) + usize::from(!ends(body)) > 1
    }

    /// A block with no recorded transfers yet.
    pub fn new(way: usize, body: &[Line], left: String) -> Self {
        Self {
            routes: vec![],
            direct: false,
            through: !ends(body),
            label: format!("close{way}"),
            name: format!("After{way}"),
            left,
        }
    }

    /// The case that carries this transfer past the shared cleanup.
    pub fn leave(&mut self, route: Route, value: Option<Expr>) -> StmtKind {
        let at = self.routes.iter().position(|one| one.same(&route)).unwrap_or_else(|| {
            self.routes.push(route);
            self.routes.len() - 1
        });
        let payload = Expr::call(&self.path(at), value.unwrap_or(Expr::Unit));
        let value = Some(Box::new(payload));
        StmtKind::Value(Expr::Leave { label: self.label.clone(), value })
    }

    /// An enum whose generic payloads are inferred from the transfers.
    pub fn declaration(&self, carries: bool) -> StmtKind {
        let mut types: Vec<_> = (0..self.routes.len()).map(|i| format!("T{i}")).collect();
        if carries {
            types.push("NextValue".to_owned());
        }
        let name = format!("{}<{}>", self.name, types.join(", "));
        if carries {
            types.pop();
        }
        let mut cases: Vec<_> =
            types.into_iter().enumerate().map(|(i, ty)| (self.case(i), ty)).collect();
        if self.through {
            let ty = if carries { "NextValue" } else { "()" };
            cases.push(("Next".into(), ty.into()));
        }
        StmtKind::OneOf { name, cases, is_read: true }
    }

    /// A route's name in its declaration.
    fn case(&self, i: usize) -> String {
        let what = match self.routes[i].to {
            Way::Caller => "Return",
            Way::Failed(_) => "Error",
            Way::Cancelled => "Cancelled",
            Way::Again(_) => "Continue",
            _ => "Break",
        };
        if self.routes[..i].iter().any(|r| {
            r.to == self.routes[i].to
                || matches!((r.to, self.routes[i].to), (Way::Failed(_), Way::Failed(_)))
        }) {
            format!("{what}{i}")
        } else {
            what.to_owned()
        }
    }

    /// The constructor on the way out, and the pattern after cleanup.
    pub fn path(&self, i: usize) -> String {
        let case = if i == self.routes.len() { "Next".into() } else { self.case(i) };
        format!("{}::{case}", self.name)
    }
}

/// The exits that cross this boundary, excluding an inner loop or a catch in the body.
fn count(lines: &[Line], local: &mut Vec<Way>, cooperative: bool) -> usize {
    let mut n = 0;
    for line in lines {
        match &line.step {
            Step::Make { what: Make::Closure { .. }, .. } => continue,
            Step::Leave { to: Way::Stop | Way::Never, .. } => continue,
            Step::Leave { to, .. } => n += usize::from(!local.contains(to)),
            Step::Catch { number, body, handlers } => {
                local.push(Way::Failed(Exit::Try(*number)));
                n += count(body, local, cooperative);
                local.pop();
                for arm in handlers {
                    n += count(&arm.body, local, cooperative) * arm.errors.len().max(1);
                }
            }

            step => {
                if step.cancelled().is_some() && (cooperative || !step.waits()) {
                    return 2;
                }
                let before = local.len();
                if let Step::Loop { way, .. } | Step::Scope { way, .. } = step {
                    local.extend([Way::Again(*way), Way::Behind(*way)]);
                }
                for block in step.below() {
                    n += count(block, local, cooperative);
                }
                local.truncate(before);
            }
        }
        if n > 1 {
            break;
        }
    }
    n
}
