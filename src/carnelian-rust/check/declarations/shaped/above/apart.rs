//! Names for the lines of an `__init__` that no line of the class below it uses.

use std::collections::BTreeSet;

use crate::syntax::tree::{visit_stmt, Expr, ExprKind, Function, Name, Stmt, StmtKind, VisitMut};

/// Writes `prefix` before every name that a function gives to something in it.
pub fn apart(function: &mut Function, prefix: &str) {
    let params = function.params.iter().map(|one| one.name.text.clone());
    let mut given = Given(params.collect());
    function.body.iter_mut().for_each(|line| visit_stmt(line, &mut given));

    let mut renamed = Renamed { given: &given.0, prefix };
    function.body.iter_mut().for_each(|line| visit_stmt(line, &mut renamed));
}

/// Collects the names that lines give.
struct Given(BTreeSet<String>);

impl VisitMut for Given {
    fn new_name(&mut self, name: &mut Name) {
        self.0.insert(name.text.clone());
    }

    fn stmt(&mut self, line: &mut Stmt) {
        let StmtKind::Unpack { target, .. } = &line.kind else {
            return;
        };
        for one in target.leaves() {
            if let ExprKind::Name(text) = &one.kind {
                self.0.insert(text.clone());
            }
        }
    }
}

/// Writes `prefix` before each of these names, where it is given and where it is used.
struct Renamed<'a> {
    given: &'a BTreeSet<String>,
    prefix: &'a str,
}

impl Renamed<'_> {
    /// The same for one name.
    fn text(&self, text: &mut String) {
        if self.given.contains(text) {
            text.insert_str(0, self.prefix);
        }
    }
}

impl VisitMut for Renamed<'_> {
    fn new_name(&mut self, name: &mut Name) {
        self.text(&mut name.text);
    }

    fn expr(&mut self, expr: &mut Expr) {
        if let ExprKind::Name(text) = &mut expr.kind {
            self.text(text);
        }
    }
}
