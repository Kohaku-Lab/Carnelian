//! Lists made from another list.

use crate::lower::declarations::{Local, Lowerer};
use crate::lower::forms::{Expr, Stmt, StmtKind};
use crate::lower::names::name;
use crate::lower::values::Rep;
use crate::program::Comprehension;
use crate::types::Type;

impl Lowerer<'_> {
    /// The list as one value.
    pub fn block(&mut self, made: &Comprehension) -> Expr {
        let out = self.plan.free("out");
        let lines = self.build(made, &out, false);

        let span = made.element.span;
        let body = lines.into_iter().map(|kind| Stmt { kind, span }).collect();
        Expr::Block { body, value: Box::new(Expr::Name(out)) }
    }

    /// The lines that build the list under the name `out`. A view holds references.
    pub fn build(&mut self, made: &Comprehension, out: &str, is_view: bool) -> Vec<StmtKind> {
        let source = self.read(&made.source);
        let (pattern, local) = self.item(made);
        let body = self.with_local(&made.name, local, |lowerer| lowerer.push(made, out, is_view));

        vec![
            StmtKind::Let { mutable: true, name: out.to_owned(), value: Expr::NoItems },
            StmtKind::For { pattern, source, body },
        ]
    }

    /// What `for` takes from the source, and the name that stands for it.
    fn item(&self, made: &Comprehension) -> (String, Local) {
        let is_plain = matches!(&made.source.ty, Type::List(item) if item.is_plain());
        let rust = name(&made.name);

        let mut inside = std::iter::once(&made.element).chain(&made.conditions);
        let is_used = inside.any(|one| one.names().contains(made.name.as_str()));
        let pattern = match (is_used, is_plain || self.holds_references(&made.source)) {
            (false, _) => "_".to_owned(),
            (true, true) => format!("&{rust}"),
            (true, false) => rust.clone(),
        };

        let rep = if is_plain { Rep::Plain } else { Rep::Ref };
        (pattern, Local { name: rust, rep, is_view: false })
    }

    /// The line that adds the element, inside its conditions.
    fn push(&mut self, made: &Comprehension, out: &str, is_view: bool) -> Vec<Stmt> {
        let element = match is_view {
            true => self.read(&made.element),
            false => self.owned(&made.element),
        };
        let push = Expr::Name(out.to_owned()).method("push", vec![element]);
        let mut body = vec![Stmt { kind: StmtKind::Value(push), span: made.element.span }];

        for condition in made.conditions.iter().rev() {
            let kind = StmtKind::If { condition: self.plain(condition), body };
            body = vec![Stmt { kind, span: condition.span }];
        }

        body
    }
}
