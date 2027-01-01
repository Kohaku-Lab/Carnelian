//! `while` and `for`.

use crate::check::checker::Checker;
use crate::check::values::Items;
use crate::diagnostics::{Diagnostic, Kind};
use crate::program::{Each, Expr, ExprKind, Role, Stmt, StmtKind, VarId};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::Type;

/// What changes the items that it goes through, for a message.
pub const LOOP: &str = "the loop";

impl Checker {
    /// A loop whose first test can also give a name a value on each visit.
    pub fn test_loop(
        &mut self,
        asked: &tree::Expr,
        body: &[tree::Stmt],
        span: Span,
    ) -> Vec<StmtKind> {
        let mut test = asked.clone();
        let Some(set) = crate::check::declarations::binding(&mut test) else {
            return vec![self.while_loop(asked, body, span)];
        };
        let tree::StmtKind::Assign { name, .. } = &set.kind else { unreachable!() };
        let mut lines = Vec::new();
        if !self.names.contains_key(&name.text) {
            lines.push(self.declare(name));
        }

        let repeated = self.repeated(Vec::new(), span, |checker| {
            let mut turn = checker.block(std::slice::from_ref(&set));
            let condition = checker.condition(&test);
            checker.assume(&test, true);
            let body = checker.block(body);
            let otherwise = vec![Stmt { kind: StmtKind::Break, span: test.span }];
            let kind = StmtKind::If { condition, body, otherwise };
            turn.push(Stmt { kind, span: test.span });
            turn
        });

        if let Some(var) = self.names.get(&name.text).and_then(|b| b.place.root()) {
            self.state.unset.remove(&var);
        }
        let condition = Expr { kind: ExprKind::Bool(true), ty: Type::Bool, span: test.span };
        lines.push(StmtKind::While { condition, body: repeated });
        lines
    }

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
        let from = source.span.end;
        let before = self.found.len();
        let outer = self.walked_call;
        if matches!(target, tree::Pattern::Name(name) if self.discarded_name(&name.text)) {
            self.walked_call = Some(Self::direct_call(source));
        }
        let (checked, part) = self.source(source);
        self.walked_call = outer;

        if self.found.len() > before {
            let each = matches!(&checked, crate::program::Source::Rust { of, .. } if self.count_would_hide_errors(of));
            if each {
                self.loop_repair(before, target, source, body);
            }
        }
        let source = checked;

        let (items, body) = self.repeated(part.places(), span, |checker| {
            let (items, mut lines) = checker.target_items(target, &part, false);
            lines.extend(checker.own_items(&items.vars));
            lines.extend(checker.block(body));
            (items, lines)
        });

        target
            .names()
            .into_iter()
            .for_each(|name| self.stays_hidden(name, (span, from), "for one in"));

        let Items { vars: items, slots } = items;
        self.source_stays(&items, &body, LOOP);
        self.producer_walk(&source, &body);

        StmtKind::For {
            each: Box::new(Each {
                items,
                slots,
                source,
                bindings: Vec::new(),
                conditions: Vec::new(),
                next: None,
            }),
            body,
        }
    }

    /// An item assignment that should be a handler on the loop source instead.
    fn loop_repair(
        &mut self,
        before: usize,
        target: &tree::Pattern,
        source: &tree::Expr,
        body: &[tree::Stmt],
    ) {
        let tree::Pattern::Name(item) = target else { return };
        let Some(first) = body.first() else { return };
        let tree::StmtKind::Assign { name, ty: None, value } = &first.kind else { return };
        let tree::ExprKind::Rescue { value, how: tree::Rescue::Stop } = &value.kind else { return };
        if !matches!(&value.kind, tree::ExprKind::Name(n) if n == &item.text) {
            return;
        }

        let rest = first.span.end..body.last().map_or(first.span.end, |line| line.span.end);
        if self.mentions.iter().any(|m| m.name == item.text && rest.contains(&m.at))
            || self.names.contains_key(&name.text)
        {
            return;
        }
        let Some(issue) = self.found[before..]
            .iter_mut()
            .find(|one| one.span == source.span && one.kind == Kind::Error)
        else {
            return;
        };

        let written = crate::syntax::write_value(source);
        let replace = format!("{written} or stop");
        let Some(stop) = issue.repairs.iter_mut().find(|r| r.write == replace) else {
            return;
        };
        stop.means = "replace the loop header and the first assignment with".into();
        stop.write = format!("for {} in {written} or stop:", name.text);
        stop.edit = None;
    }

    /// Checks that a name behind `for` or `case` had no value that is looked at after the lines at `span`,
    /// where Python has the last item. The name means the new one `from` there on, and `write` is how another
    /// one is written.
    pub fn stays_hidden(&mut self, name: &tree::Name, (span, from): (Span, usize), write: &str) {
        let is_new = !self.names.contains_key(&name.text);
        let comes_again = |at: usize| {
            let mut loops = self.loops.iter().map(|one| one.span);
            loops.any(|around| (around.start..span.start).contains(&at))
        };

        let mut said = self.mentions.iter().filter(|mention| mention.name == name.text);
        if !is_new && said.any(|mention| mention.at >= span.end || comes_again(mention.at)) {
            let message =
                format!("`{}` has a value already, and Python would replace it", name.text);
            self.wrong_type(name.span, message, "use another name", write.to_owned());
            return;
        }
        self.hides(name, (span.start, from), write);
    }

    /// The lines that give an item a variable of its own, where its name gets another value in a
    /// block of the loop.
    pub fn own_items(&mut self, items: &[VarId]) -> Vec<Stmt> {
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
        self.name_var(name, var);
        StmtKind::Set { var, value, is_first: true }
    }
}

impl Checker {
    /// Checks that what a loop goes through stays the same one, when the loop changes its items.
    pub fn source_stays(&mut self, items: &[VarId], body: &[Stmt], who: &str) {
        for item in items.iter().filter(|item| self.vars[**item].changes) {
            let Some(from) = self.origin(*item) else {
                continue;
            };
            let Some(span) = replaced_in(body, &from) else {
                continue;
            };

            let name = &self.vars[*item].name;
            let message = format!("{who} changes `{name}`, and this replaces what it is in");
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
            StmtKind::Unpack { slot, .. } => {
                place.root().is_some_and(|root| slot.vars().contains(&root))
            }
            _ => false,
        };
        let mut blocks = line.blocks().into_iter();
        is_it.then_some(line.span).or_else(|| blocks.find_map(|block| replaced_in(block, place)))
    })
}

/// The values in lines and in the blocks below them.
pub fn every_value(lines: &[Stmt]) -> Vec<&Expr> {
    let mut values = Vec::new();
    collect(lines, &mut values);
    values
}

/// Collects the values in lines and in the blocks below them.
fn collect<'a>(lines: &'a [Stmt], values: &mut Vec<&'a Expr>) {
    for line in lines {
        values.extend(line.values());
        line.blocks().into_iter().for_each(|block| collect(block, values));
    }
}
