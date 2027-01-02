//! `if`, `elif` and `else`.

use crate::check::checker::Checker;
use crate::check::flow::{given_everywhere, Given};
use crate::check::values::given_in;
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
            let bound = || all.iter().flat_map(|body| given_in(body)).collect();
            let given = given_everywhere(&all, &|one| self.exits_behind(one, bound));
            lines = self.declare_all(given, None);
        }

        lines.extend(self.branch(branches, otherwise));
        lines
    }

    /// The names that every way through a line gives a value, as far as they are new. What a `with` holds until `end`
    /// has its own.
    pub fn declare_all(&mut self, given: Given, end: Option<usize>) -> Vec<StmtKind> {
        let mut lines = Vec::new();
        for (text, name) in given {
            let is_held = self.is_only_held(text, name.span.start, end);
            if !self.names.contains_key(text) && !is_held {
                lines.push(self.declare(&name));
            }
        }
        lines
    }

    /// A local annotation establishes a type without satisfying a read of the name.
    pub fn declare_local(&mut self, name: &tree::Name, written: &tree::TypeName) -> StmtKind {
        self.is_not_const(name);
        let ty = self.type_of(written);
        if self.names.contains_key(&name.text) {
            let why = format!("`{}` already has a declaration", name.text);
            self.wrong(crate::diagnostics::Kind::Name, name.span, why);
            return StmtKind::Pass;
        }
        if self.discarded_name(&name.text) {
            return StmtKind::Pass;
        }
        self.unassigned(name, ty)
    }

    /// A variable that has no value yet.
    pub fn declare(&mut self, name: &tree::Name) -> StmtKind {
        self.unassigned(name, Type::Broken)
    }

    /// The same uninitialized slot for a declaration or a name set on every branch.
    fn unassigned(&mut self, name: &tree::Name, ty: Type) -> StmtKind {
        let var = self.variable(&name.text, ty, Role::Local, name.span);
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
            let Some(here) = body.last() else { return checker.block(body) };
            let returning = matches!(here.kind, tree::StmtKind::Return(_));
            let end = otherwise.last().or_else(|| others.last()?.1.last());

            // A return skips the rest of the function, but never a pending cleanup.
            let until = match end {
                _ if returning && checker.tries.is_empty() && checker.sealed.is_none() => {
                    usize::MAX
                }
                Some(last) => last.span.end,
                None => return checker.block(body),
            };

            checker.other_arms.push(here.span.end..until);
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
