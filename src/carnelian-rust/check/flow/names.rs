//! What names mean.

use crate::check::checker::Checker;
use crate::program::{Expr, ExprKind, Role, VarId, Variable};
use crate::source::Span;
use crate::syntax::tree::Name;
use crate::types::Type;

/// What a name means: a variable, or a field of one.
#[derive(Clone, Debug)]
pub struct Binding {
    pub name: String,
    pub place: Expr,
    /// How many blocks are around the line that gave the name its meaning.
    pub depth: usize,
    /// Where the name stands there.
    pub site: usize,
}

impl Checker {
    /// Adds a variable to the function.
    pub fn variable(&mut self, name: &str, ty: Type, role: Role, span: Span) -> VarId {
        self.notes_absent(&ty);
        self.vars.push(Variable::new(name, ty, role, span.start));
        self.vars.len() - 1
    }

    /// A value that is worked out once and then used by `body`. A variable is there already.
    pub fn once(
        &mut self,
        name: &str,
        value: Expr,
        body: impl FnOnce(&mut Self, Expr) -> Expr,
    ) -> (ExprKind, Type) {
        if matches!(value.kind, ExprKind::Local(_) | ExprKind::Int(_) | ExprKind::Limit(_))
            || value.ty == Type::None && matches!(value.kind, ExprKind::Nothing)
        {
            let body = body(self, value);
            return (body.kind, body.ty);
        }

        self.held_once(name, value, body)
    }

    /// One fresh binding, even when the expression is a name that can be rebound.
    pub fn held_once(
        &mut self,
        name: &str,
        value: Expr,
        body: impl FnOnce(&mut Self, Expr) -> Expr,
    ) -> (ExprKind, Type) {
        let (ty, span) = (value.ty.clone(), value.span);
        let var = self.variable(name, ty, Role::Waiting, span);

        let local = self.local(var, span);
        let body = body(self, local);
        let ty = body.ty.clone();
        (ExprKind::Hold { var, value: Box::new(value), body: Box::new(body) }, ty)
    }

    /// Forgets the variables of lines that are read again, except the first `count`.
    pub fn forget_vars(&mut self, count: usize) {
        self.vars.truncate(count);
        self.local_params.retain(|var, _| *var < count);
        self.hidden.retain(|one| one.var.is_none_or(|var| var < count));
    }

    /// Whether a binding discards its value instead of introducing a name.
    pub fn discarded_name(&self, name: &str) -> bool {
        name == "_" && !self.mentions.iter().any(|one| one.name == "_")
    }

    /// Lets a name mean a variable.
    pub fn name_var(&mut self, name: &Name, var: VarId) {
        if self.discarded_name(&name.text) {
            return;
        }
        let place = self.local(var, name.span);
        self.name_place(name, place);
    }

    /// Lets a name mean a place.
    pub fn name_place(&mut self, name: &Name, place: Expr) {
        let (text, site) = (name.text.clone(), name.span.start);
        let binding = Binding { name: text, place, depth: self.depth, site };
        self.names.insert(name.text.clone(), binding);
    }

    /// The value of a variable.
    pub fn local(&self, var: VarId, span: Span) -> Expr {
        Expr { kind: ExprKind::Local(var), ty: self.vars[var].ty.clone(), span }
    }

    /// What a name means, if it has a value by now.
    pub fn meaning(&self, name: &str) -> Option<&Binding> {
        self.names.get(name).filter(|binding| match binding.place.kind {
            ExprKind::Local(var) => !self.state.unset.contains(&var),
            _ => true,
        })
    }

    /// Lets a name mean what `place` is. In Python they are one and the same, so no Rust is needed.
    pub fn alias(&mut self, name: &Name, place: Expr) {
        if let Some(root) = place.root() {
            self.vars[root].has_alias |= self.vars[root].name != name.text;
        }

        self.name_place(name, place);
        self.aliases.push(self.names[&name.text].clone());
    }
}
