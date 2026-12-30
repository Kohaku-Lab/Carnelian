//! What names mean.

use crate::check::checker::Checker;
use crate::check::sharing::Nodes;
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
        self.vars.push(Variable::new(name, ty, role, span.start));
        self.state.heap.vars.push(Nodes::new());
        self.vars.len() - 1
    }

    /// Whether a binding discards its value instead of introducing a name.
    pub fn discarded_name(&self, name: &str) -> bool {
        name == "_" && !self.mentions.iter().any(|one| one.name == "_")
    }

    /// Lets a name mean a variable.
    pub fn name_var(&mut self, name: &Name, var: VarId) {
        if self.discarded_name(&name.text) {
            self.state.heap.vars[var].clear();
            return;
        }
        let place = self.local(var, name.span);
        self.name_place(name, place);
    }

    /// Lets a name mean a place.
    pub fn name_place(&mut self, name: &Name, place: Expr) {
        let (text, site) = (name.text.clone(), name.span.start);
        let before = self.names.get(&text).and_then(|before| before.place.root());
        if let Some(before) = before.filter(|before| Some(*before) != place.root()) {
            // A function that looks at the name would look at the new value in Python.
            self.nobody_looks(before, name.span);
        }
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

    /// Gives a name that means a place a variable of its own instead. The function is checked again
    /// from its start, now that this is known.
    pub fn set_apart(&mut self, site: usize) {
        if self.by_steps {
            return;
        }
        self.again |= self.apart.insert(site);
    }

    /// Notes that something else may be at `place` from now on. Names for what was there need a
    /// variable of their own. With `is_whole` the place itself is replaced, not only its parts.
    pub fn replaced(&mut self, place: &Expr, is_whole: bool) {
        self.lose(|alias| place.holds(&alias.place) && (is_whole || !alias.place.holds(place)));
    }

    /// Notes that a variable gets another value, which names may count on to find their place.
    pub fn moved(&mut self, var: VarId) {
        self.lose(|alias| alias.place.root() != Some(var) && alias.place.vars().contains(&var));
    }

    /// Gives the names for which `is_lost` holds a variable of their own, if they are used again.
    pub fn lose(&mut self, is_lost: impl Fn(&Binding) -> bool) {
        if self.by_steps {
            return;
        }
        let lost = self.aliases.iter().filter(|alias| is_lost(alias));
        let used = lost.filter(|alias| self.is_used(alias, self.line));
        let sites: Vec<usize> = used.map(|alias| alias.site).collect();

        sites.into_iter().for_each(|site| self.set_apart(site));
    }
}
