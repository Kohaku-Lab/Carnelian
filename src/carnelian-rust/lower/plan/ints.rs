//! Which ints have a type in Rust. A number that is written out has none until something else says it, and is
//! an `i32` when nothing does.

use std::collections::HashSet;

use crate::program::{Expr, ExprKind, Function, Role, Stmt, StmtKind, VarId};
use crate::types::builtins::Function as Builtin;
use crate::types::Type;

/// The variables that are an `i64` for sure.
#[derive(Default)]
pub struct Ints {
    /// Those that some line gives such a value.
    typed: HashSet<VarId>,
    /// Those that begin with one, so that every line knows it.
    settled: HashSet<VarId>,
}

impl Ints {
    /// Goes through a function.
    pub fn new(function: &Function) -> Self {
        let vars = function.vars.iter().enumerate();
        let params = vars.filter(|(_, var)| matches!(var.role, Role::Param(_)));
        let settled: HashSet<VarId> = params.map(|(at, _)| at).collect();

        let mut ints = Ints { typed: settled.clone(), settled };
        ints.block(&function.body);
        ints
    }

    /// Goes through the lines of a block.
    fn block(&mut self, lines: &[Stmt]) {
        for line in lines {
            if let StmtKind::Set { var, value, is_first } = &line.kind {
                if self.is_typed(value) {
                    self.typed.insert(*var);
                }
                if *is_first && self.is_settled(value) {
                    self.settled.insert(*var);
                }
            }
            line.blocks().into_iter().for_each(|block| self.block(block));
        }
    }

    /// Whether a value is an `i64` once the whole function is read.
    pub fn is_typed(&self, value: &Expr) -> bool {
        says_type(value, &self.typed)
    }

    /// Whether a value is an `i64` where it stands, so that a method of it can be called.
    pub fn is_settled(&self, value: &Expr) -> bool {
        says_type(value, &self.settled)
    }
}

/// Whether a value says its type, or is one of these variables.
fn says_type(value: &Expr, known: &HashSet<VarId>) -> bool {
    match &value.kind {
        ExprKind::Local(var) => known.contains(var),
        ExprKind::Field { of, .. } => {
            matches!(of.ty.bare(), Type::Class(_, args) if args.is_empty())
        }
        ExprKind::Call { types, .. } | ExprKind::CallMethod { types, .. } => types.is_empty(),

        ExprKind::Widened(_) | ExprKind::Const(_) | ExprKind::ClassConst { .. } => true,
        ExprKind::Arithmetic { .. } => true,
        ExprKind::Builtin { function, args } => match function {
            Builtin::Len | Builtin::Int => true,
            Builtin::Min | Builtin::Max => args.len() > 1,
            _ => false,
        },
        _ => false,
    }
}
