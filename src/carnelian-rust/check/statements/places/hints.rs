//! Show a refused change at the original container rather than at a copy of its item.

use crate::check::checker::Checker;
use crate::diagnostics::Repair;
use crate::program;
use crate::syntax::tree::{Expr, ExprKind, Stmt, StmtKind};
use crate::syntax::write_value;

impl Checker {
    /// Suggest taking an item out when it would otherwise be in two lists of one object.
    pub fn suggest_move(&mut self, into: &program::Expr, item: &program::Expr) {
        let program::ExprKind::Index { of, at } = &item.kind else { return };
        let Some(owner) = of.root() else { return };
        if !self.is_lent(owner) || into.root() != Some(owner) || into.holds(of) {
            return;
        }

        let (file, span) = self.resolve_span(item.span);
        let Some(name) = file.text.get(span.start..span.end) else { return };
        if self.meaning(name).is_none() {
            return;
        }
        let (file, list) = self.resolve_span(of.span);
        let (_, index) = self.resolve_span(at.span);
        let Some(list) = file.text.get(list.start..list.end) else { return };
        let Some(index) = file.text.get(index.start..index.end) else { return };

        let write = format!("{name} = {list}.pop({index})");
        let means = format!("to move `{name}`, take it out first");
        let hint = Repair { means, write, edit: None };
        self.found.last_mut().unwrap().repairs.insert(0, hint);
    }

    /// Show the original index or key beside the operation that changes the item.
    pub fn suggest_entry(&mut self, lines: &[Stmt], start: usize) {
        for i in start..self.found.len() {
            let at = self.found[i].span.start;
            let Some((item, owner)) = self.item_changes.get(&at) else { continue };
            let mut before = Vec::new();
            let Some(line) = preceding(lines, at, &mut before) else { continue };
            let Some(entry) = before.iter().rev().find_map(|line| access(line, owner, item)) else {
                continue;
            };

            let (file, span) = self.resolve_span(line.span);
            let Some(text) = file.text.get(span.start..span.end) else { continue };
            let Some(tail) = text.strip_prefix(item) else { continue };
            let write = format!("{entry}{tail}");
            let hint = Repair { means: format!("change the item in `{owner}`"), write, edit: None };
            let repairs = &mut self.found[i].repairs;
            let first = repairs.iter().take_while(|r| r.edit.is_some()).count();
            repairs.insert(first, hint);
            self.item_changes.remove(&at);
        }
    }
}

/// Statements before the rejected operation, including those outside its branch.
fn preceding<'a>(lines: &'a [Stmt], at: usize, before: &mut Vec<&'a Stmt>) -> Option<&'a Stmt> {
    for line in lines {
        if line.span.start == at {
            return Some(line);
        }
        if line.span.start < at && at < line.span.end {
            return line.blocks().into_iter().find_map(|body| preceding(body, at, before));
        }
        if line.span.end < at {
            before.push(line);
        }
    }
    None
}

/// How to reach an item where it was stored or unpacked.
fn access(line: &Stmt, owner: &str, item: &str) -> Option<String> {
    match &line.kind {
        StmtKind::Assign { name, value, .. } if name.text == item => lookup(value, owner),
        StmtKind::Assign { name, value, .. } if name.text == owner => match &value.kind {
            ExprKind::List(items) | ExprKind::Tuple(items) => index(items, owner, item),
            ExprKind::Dict(entries) => {
                let (key, _) = entries.iter().find(|(_, value)| value.name() == Some(item))?;
                Some(indexed(owner, key))
            }
            _ => None,
        },

        StmtKind::Unpack { target, rest: None, value } if value.name() == Some(owner) => {
            let ExprKind::Tuple(names) = &target.kind else { return None };
            index(names, owner, item)
        }
        StmtKind::Put { place, value } if value.name() == Some(item) => lookup(place, owner),
        _ => None,
    }
}

/// A position in a list or tuple.
fn index(names: &[Expr], owner: &str, item: &str) -> Option<String> {
    let at = names.iter().position(|name| name.name() == Some(item))?;
    Some(format!("{owner}[{at}]"))
}

/// Do not suggest evaluating a key again if it may now refer to a different entry.
fn indexed(owner: &str, key: &Expr) -> String {
    let index = match &key.kind {
        ExprKind::Text(_) | ExprKind::Int(_) | ExprKind::Bool(_) | ExprKind::Bytes(_) => {
            write_value(key)
        }
        _ => "...".to_owned(),
    };
    format!("{owner}[{index}]")
}

/// A lookup with a default must store it before changing it.
fn lookup(value: &Expr, owner: &str) -> Option<String> {
    match &value.kind {
        ExprKind::Index { of, at } if of.name() == Some(owner) => Some(indexed(owner, at)),
        ExprKind::Call { callee, args } => {
            let ExprKind::Attribute { name, of } = &callee.kind else { return None };
            if of.name() != Some(owner) || name.text != "get" || args.len() != 2 {
                return None;
            }
            Some(write_value(value).replacen(".get(", ".setdefault(", 1))
        }
        _ => None,
    }
}
