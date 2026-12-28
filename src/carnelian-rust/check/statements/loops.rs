//! `while` and `for`.

use crate::check::checker::Checker;
use crate::diagnostics::{Diagnostic, Kind};
use crate::program::{Each, Expr, ExprKind, Role, Stmt, StmtKind, VarId};
use crate::source::Span;
use crate::syntax::tree;

impl Checker {
    /// `while condition:`, which stands at `span`.
    pub fn while_loop(
        &mut self,
        condition: &tree::Expr,
        body: &[tree::Stmt],
        span: Span,
    ) -> StmtKind {
        let (condition, body) = self.repeated(Vec::new(), span, |checker| {
            checker.line = condition.span.start;
            let asked = checker.condition(condition);
            checker.assume(condition, true);
            (asked, checker.block(body))
        });

        StmtKind::While { condition, body }
    }

    /// `for target in source:`, which stands at `span`.
    pub fn for_loop(
        &mut self,
        target: &tree::Pattern,
        source: &tree::Expr,
        body: &[tree::Stmt],
        span: Span,
    ) -> StmtKind {
        let (source, part) = self.source(source);

        let (items, body) = self.repeated(part.places(), span, |checker| {
            let items = checker.items(target, &part);
            let mut lines = checker.own_items(&items);
            lines.extend(checker.block(body));
            (items, lines)
        });

        target.names().into_iter().for_each(|name| self.stays_hidden(name, span));

        let mut values = Vec::new();
        collect(&body, &mut values);
        self.items_alone(&items, &values);
        self.source_stays(&items, &body);
        StmtKind::For { each: Box::new(Each { items, source, conditions: Vec::new() }), body }
    }

    /// Checks that a name behind `for` had no value that is looked at after the loop at `span`, where
    /// Python has the last item.
    fn stays_hidden(&mut self, name: &tree::Name, span: Span) {
        if !self.names.contains_key(&name.text) {
            return;
        }

        let comes_again = |at: usize| {
            let mut loops = self.loops.iter().map(|one| one.span);
            loops.any(|around| (around.start..span.start).contains(&at))
        };
        let mut said = self.mentions.iter().filter(|mention| mention.name == name.text);
        if said.any(|mention| mention.at >= span.end || comes_again(mention.at)) {
            let message =
                format!("`{}` has a value already, and Python would replace it", name.text);
            self.wrong_type(name.span, message, "use another name", "for one in".to_owned());
        }
    }

    /// The lines that give an item a variable of its own, where its name gets another value in a
    /// block of the loop.
    fn own_items(&mut self, items: &[VarId]) -> Vec<Stmt> {
        let mut lines = Vec::new();

        for item in items {
            let variable = &self.vars[*item];
            if self.apart.contains(&variable.site) {
                let span = Span::new(variable.site, variable.site + variable.name.len());
                let name = tree::Name { text: variable.name.clone(), span };
                lines.push(Stmt { kind: self.own_copy(&name, *item), span });
            }
        }

        lines
    }

    /// Gives a name a variable with a copy of what is in `var`, which it means so far.
    pub fn own_copy(&mut self, name: &tree::Name, var: VarId) -> StmtKind {
        let (ty, value) = (self.vars[var].ty.clone(), self.local(var, name.span));

        let var = self.variable(&name.text, ty, Role::Local, name.span);
        self.land(var, &value);
        self.name_var(name, var);
        StmtKind::Set { var, value, is_first: true }
    }

    /// Checks that none of these values, which stand in a loop, looks at what the loop goes
    /// through, when it changes the items of that.
    pub fn items_alone(&mut self, items: &[VarId], values: &[&Expr]) {
        for item in items.iter().filter(|item| self.vars[**item].changes) {
            let Some(from) = self.vars[*item].from.clone() else {
                continue;
            };
            let from = match &from.kind {
                ExprKind::Slice { of, .. } => of,
                _ => &from,
            };

            let mut places = values.iter().flat_map(|value| value.places());
            if let Some(place) = places.find(|place| place.overlaps(from)) {
                let name = &self.vars[*item].name;
                let message = format!("the loop changes `{name}`, and this looks at all of them");
                let wrong = Diagnostic::new(Kind::Type, place.span, message);
                let write = "for at in range(len(xs)):".to_owned();
                self.found.push(wrong.or("go through the numbers of the items", write));
                return;
            }
        }
    }
}

impl Checker {
    /// Checks that what a loop goes through stays the same one, when the loop changes its items.
    fn source_stays(&mut self, items: &[VarId], body: &[Stmt]) {
        for item in items.iter().filter(|item| self.vars[**item].changes) {
            let Some(from) = &self.vars[*item].from else {
                continue;
            };
            let Some(span) = replaced_in(body, from) else {
                continue;
            };

            let name = &self.vars[*item].name;
            let message = format!("the loop changes `{name}`, and this replaces what it is in");
            let wrong = Diagnostic::new(Kind::Type, span, message);
            self.found.push(wrong.or("use another name", "other = ..."));
            return;
        }
    }
}

/// Where a place, or what it is in, gets another value in lines and in the blocks below them.
fn replaced_in(lines: &[Stmt], place: &Expr) -> Option<Span> {
    lines.iter().find_map(|line| {
        let is_it = match &line.kind {
            StmtKind::Set { var, .. } => Some(*var) == place.root(),
            StmtKind::Put { place: target, .. } => target.holds(place),
            _ => false,
        };
        let mut blocks = line.blocks().into_iter();
        is_it.then_some(line.span).or_else(|| blocks.find_map(|block| replaced_in(block, place)))
    })
}

/// Collects the values in lines and in the blocks below them.
fn collect<'a>(lines: &'a [Stmt], values: &mut Vec<&'a Expr>) {
    for line in lines {
        values.extend(line.values());
        line.blocks().into_iter().for_each(|block| collect(block, values));
    }
}
