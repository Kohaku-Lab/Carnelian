//! Which functions may take so long that others of Python should run meanwhile.

use std::collections::BTreeSet;

use crate::lower::declarations::Lowerer;
use crate::lower::errors::full_name;
use crate::lower::forms::Way;
use crate::lower::python::binding::way;
use crate::program::{Expr, ExprKind, Function, Program, Stmt, StmtKind};
use crate::types::builtins;

impl Lowerer<'_> {
    /// Whether Python can go on while a function runs: that holds no object of Python, and takes long enough for
    /// it to be worth it.
    pub fn may_release(&self, one: &Function) -> bool {
        let holds = |way: Way| matches!(way, Way::Object | Way::ChangedObject);
        self.long.contains(&one.name) && !one.params.iter().any(|param| holds(way(param)))
    }
}

/// The functions with a loop in them, or that wait for something, or that call one of these.
pub fn long_ones(program: &Program) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    loop {
        let more = program.all_functions().filter_map(|(one, class)| {
            let name = full_name(&one.name, class);
            (!found.contains(&name) && is_long(&one.body, &found)).then_some(name)
        });
        let more: Vec<String> = more.collect();
        if more.is_empty() {
            return found;
        }
        found.extend(more);
    }
}

/// Whether one of these lines takes long, where `known` are functions that do.
fn is_long(lines: &[Stmt], known: &BTreeSet<String>) -> bool {
    lines.iter().any(|line| {
        let is_loop =
            matches!(line.kind, StmtKind::For { .. } | StmtKind::While { .. } | StmtKind::Rust(_));
        let mut has_one = is_loop;
        for value in line.values() {
            value.walk(&mut |one| has_one |= is_slow(one, known));
        }
        has_one || line.blocks().into_iter().any(|block| is_long(block, known))
    })
}

/// Whether a value takes long by itself, without what is inside of it.
fn is_slow(value: &Expr, known: &BTreeSet<String>) -> bool {
    use builtins::Function::{ReadBytes, ReadText, Sum, WriteBytes, WriteText};

    match &value.kind {
        ExprKind::Call { function, .. } => known.contains(function),
        ExprKind::CallMethod { class, name, .. } => known.contains(&full_name(name, Some(class))),
        ExprKind::Builtin { function, .. } => {
            matches!(function, ReadBytes | ReadText | Sum | WriteBytes | WriteText)
        }

        ExprKind::Comprehension(_) | ExprKind::DictComprehension(_) => true,
        ExprKind::SetComprehension(_) | ExprKind::Test(_) => true,
        ExprKind::Sort(_) | ExprKind::Sorted(_) | ExprKind::Rust(_) => true,
        _ => false,
    }
}
