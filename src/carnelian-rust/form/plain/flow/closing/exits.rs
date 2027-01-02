//! The ways out of a scope, and what each of them carries past the closing lines.

use crate::form::rust::{Expr, Stmt, StmtKind};
use crate::program::Exit;
use crate::steps::{ends, Line, Make, Slot, Step, Way};

/// A way out of a scope.
#[derive(Clone, Debug)]
pub struct Route {
    pub to: Way,
    /// What it carries, worked out before the closing lines.
    pub slot: Option<Slot>,
    /// The error, where one of several was chosen already.
    pub known: Option<String>,
    /// The errors that it may carry.
    pub errors: Vec<String>,
    /// The function whose error type holds them, if there are several.
    pub source: Option<String>,
}

impl Route {
    /// Whether the scope is left by an error or a cancellation.
    pub fn failed(&self) -> bool {
        matches!(self.to, Way::Failed(_) | Way::Cancelled)
    }

    /// Whether both go to one place with values of one type.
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
    /// Whether the end of the block is reached, too.
    pub through: bool,
    /// Whether the block has just one way out, so that nothing tells them apart.
    pub direct: bool,
    /// Whether a type of Rust tells them apart, in place of an enum.
    short: bool,
    /// Whether the end of the block has values for the lines behind it.
    carries: bool,
    /// The label of the block.
    pub label: String,
    /// The variable that says which way was taken.
    pub left: String,
    /// The name of the enum.
    name: String,
}

impl Exits {
    /// Whether more than one way leads from a body to its closing lines.
    pub fn shared(body: &[Line], cooperative: bool) -> bool {
        count(body, &mut Vec::new(), cooperative) + usize::from(!ends(body)) > 1
    }

    /// The ways out of a block, none so far.
    pub fn new(way: usize, body: &[Line], left: String) -> Self {
        Self {
            routes: vec![],
            direct: false,
            short: false,
            carries: false,
            through: !ends(body),
            label: format!("close{way}"),
            name: format!("After{way}"),
            left,
        }
    }

    /// Notes a way out. Gives what stands there in place of the leaving.
    pub fn leave(&mut self, route: Route, value: Option<Expr>) -> StmtKind {
        let at = self.routes.iter().position(|one| one.same(&route)).unwrap_or_else(|| {
            self.routes.push(route);
            self.routes.len() - 1
        });
        let payload = Expr::call(&self.path(at), value.unwrap_or(Expr::Unit));
        let value = Some(Box::new(payload));
        StmtKind::Value(Expr::Leave { label: self.label.clone(), value })
    }

    /// Turns two ways into a `bool`, an `Option` or a `Result`, and rewrites the body for that.
    pub fn shorten(&mut self, body: &mut [Stmt], carries: bool) -> bool {
        if self.routes.len() + usize::from(self.through) != 2 {
            return false;
        }
        let previous: Vec<_> = (0..self.routes.len()).map(|i| self.path(i)).collect();
        self.short = true;
        self.carries = carries;
        self.rewrite(body, &previous);
        true
    }

    /// Whether a `bool` tells the ways apart.
    pub fn flag(&self) -> bool {
        self.optional() && self.routes[0].slot.is_none()
    }

    /// Whether an `Option` does.
    pub fn optional(&self) -> bool {
        self.short && self.through && !self.carries
    }

    /// Gives the ways out of this block in these lines the constructors that they have now.
    fn rewrite(&self, lines: &mut [Stmt], previous: &[String]) {
        for line in lines {
            for block in line.kind.blocks_mut() {
                self.rewrite(block, previous);
            }
            for expr in line.kind.values_mut() {
                self.rewrite_expr(expr, previous);
            }
        }
    }

    /// The same in a value.
    fn rewrite_expr(&self, expr: &mut Expr, previous: &[String]) {
        // A nested cleanup owns its transfers. Its dispatch follows the labelled expression.
        if matches!(expr, Expr::Labelled { label, .. } if label.starts_with("close")) {
            return;
        }

        if let Expr::Leave { label, value: Some(value) } = expr {
            if *label == self.label {
                self.rename(value, previous);
                return;
            }
        }

        if let Some(lines) = expr.lines_mut() {
            self.rewrite(lines, previous);
        }
        for child in expr.all_parts_mut() {
            self.rewrite_expr(child, previous);
        }
    }

    /// What one transfer gives, with the constructor that its route has now.
    fn rename(&self, value: &mut Expr, previous: &[String]) {
        let Expr::Call { function, .. } = value else { return };
        let Some(i) = previous.iter().position(|old| old == function) else { return };

        if self.flag() {
            *value = Expr::Bool(false);
        } else {
            *function = self.path(i);
        }
    }

    /// The enum of all ways, with a type parameter for what each carries.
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
        if self.short {
            if self.optional() {
                return "Some".into();
            }
            if self.carries {
                return if i == 0 { "Err".into() } else { "Ok".into() };
            }
            let failed = self.routes.iter().position(Route::failed).unwrap_or(1);
            return if i == failed { "Err".into() } else { "Ok".into() };
        }
        let case = if i == self.routes.len() { "Next".into() } else { self.case(i) };
        format!("{}::{case}", self.name)
    }
}

/// How many ways lead out of these lines, up to two.
fn count(lines: &[Line], local: &mut Vec<Way>, cooperative: bool) -> usize {
    let mut n = 0;
    for line in lines {
        match &line.step {
            Step::Make { what: Make::Closure { .. }, .. } => continue,
            Step::Leave { to: Way::Stop | Way::Never | Way::Ended, .. } => continue,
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
