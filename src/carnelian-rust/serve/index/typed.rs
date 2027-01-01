//! Inferred types and local bindings at source locations.

use std::collections::BTreeMap;

use crate::program::{Expr, ExprKind, Program, Role, Stmt, StmtKind, Variable};
use crate::source::{SourceFile, Span};
use crate::syntax::tree::Name;
use crate::types::Type;

/// A local name with the range of the function that declares it.
pub struct Local {
    pub name: Name,
    pub ty: Type,
    pub scope: Span,
    pub role: Role,
}

/// Checked names and expressions keyed by their source offsets.
#[derive(Default)]
pub struct Types {
    pub numbers: crate::types::Numbers,
    pub locals: BTreeMap<usize, Local>,
    pub bindings: BTreeMap<usize, usize>,
    pub types: BTreeMap<usize, String>,
    pub receivers: BTreeMap<usize, Type>,
}

impl Types {
    /// Record each function's local identities and the types in its body.
    pub fn add(&mut self, file: &SourceFile, program: &Program, scopes: &BTreeMap<usize, Span>) {
        for (function, _) in program.all_functions() {
            let Some(&scope) = scopes.get(&function.span.start) else { continue };
            for var in &function.vars {
                let span = Span::new(var.site, var.site + var.name.len());
                if file.text.get(span.start..span.end) != Some(&var.name) || var.ty == Type::Broken
                {
                    continue;
                }

                let name = Name { text: var.name.clone(), span };
                let local = Local { name, ty: var.ty.clone(), scope, role: var.role };
                self.locals.insert(var.site, local);
                self.bindings.insert(var.site, var.site);
            }

            self.block(file, &function.body, &function.vars);
        }
    }

    /// Add names read and written in one lexical block.
    fn block(&mut self, file: &SourceFile, body: &[Stmt], vars: &[Variable]) {
        for stmt in body {
            if let StmtKind::Set { var, .. } = stmt.kind {
                self.bind(file, stmt.span.start, &vars[var]);
            }

            for value in stmt.values() {
                value.walk(&mut |one| self.expression(file, one, vars));
            }
            for nested in stmt.blocks() {
                self.block(file, nested, vars);
            }
        }
    }

    /// Identify a local by its declaration, not by its spelling.
    fn bind(&mut self, file: &SourceFile, at: usize, var: &Variable) {
        if !self.locals.contains_key(&var.site) || at > file.text.len() {
            return;
        }
        if file.text[at..].starts_with(&var.name) {
            self.bindings.insert(at, var.site);
        }
    }

    /// The outer expression carries any narrowing known at this occurrence.
    fn expression(&mut self, file: &SourceFile, value: &Expr, vars: &[Variable]) {
        let span = value.span;
        if span.end > file.text.len() || value.ty == Type::Broken {
            return;
        }
        self.receivers.entry(span.end).or_insert_with(|| value.ty.clone());

        match &value.kind {
            ExprKind::Local(var) => {
                self.bind(file, span.start, &vars[*var]);
                self.types.entry(span.start).or_insert_with(|| self.numbers.shown(&value.ty));
            }
            ExprKind::Known(_) => {
                self.types.insert(span.start, self.numbers.shown(&value.ty));
            }
            ExprKind::Closure(one) => self.block(file, &one.body, vars),
            _ => {}
        }
    }
}
