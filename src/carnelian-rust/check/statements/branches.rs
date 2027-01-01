//! `if`, `elif` and `else`.

use crate::check::checker::Checker;
use crate::check::flow::given_everywhere;
use crate::program::{Role, Stmt, StmtKind};
use crate::syntax::tree;
use crate::types::Type;

impl Checker {
    /// Every branch of an `if`. A name that gets a value in all of them has one after it.
    pub fn branches(
        &mut self,
        branches: &[(tree::Expr, Vec<tree::Stmt>)],
        otherwise: &[tree::Stmt],
    ) -> Vec<StmtKind> {
        let mut lines = Vec::new();

        if !otherwise.is_empty() {
            let bodies = branches.iter().map(|(_, body)| body.as_slice());
            let all: Vec<&[tree::Stmt]> = bodies.chain([otherwise]).collect();
            for (text, name) in given_everywhere(&all) {
                let is_held = self.is_only_held(text, name.span.start, None);
                if !self.names.contains_key(text) && !is_held {
                    lines.push(self.declare(&name));
                }
            }
        }

        lines.extend(self.branch(branches, otherwise));
        lines
    }

    /// A variable that has no value yet.
    pub fn declare(&mut self, name: &tree::Name) -> StmtKind {
        let var = self.variable(&name.text, Type::Broken, Role::Local, name.span);
        self.name_var(name, var);
        self.state.unset.insert(var);

        StmtKind::Declare(var)
    }

    /// The first branch, with the others as what happens otherwise.
    fn branch(
        &mut self,
        branches: &[(tree::Expr, Vec<tree::Stmt>)],
        otherwise: &[tree::Stmt],
    ) -> Option<StmtKind> {
        let ((asked, body), others) = branches.split_first()?;
        self.line = asked.span.start;
        let condition = self.condition(asked);

        let start = self.state.clone();
        let (body, first) = self.way(&start, |checker| {
            checker.assume(asked, true);
            let end = otherwise.last().or_else(|| others.last()?.1.last());
            let Some((here, end)) = body.last().zip(end) else { return checker.block(body) };
            checker.other_arms.push(here.span.end..end.span.end);
            let lines = checker.block(body);
            checker.other_arms.pop();
            lines
        });
        let (otherwise, second) = self.way(&start, |checker| {
            checker.assume(asked, false);

            match others {
                [] => checker.block(otherwise),
                [(next, _), ..] => {
                    let span = next.span;
                    let kind = checker.branch(others, otherwise);
                    kind.into_iter().map(|kind| Stmt { kind, span }).collect()
                }
            }
        });
        self.meet([first, second]);

        Some(StmtKind::If { condition, body, otherwise })
    }
}
