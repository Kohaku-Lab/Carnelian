//! Lists made from another list.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Stmt, StmtKind};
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
        let pattern = self.item(made);
        let body = self.push(made, out, is_view);

        vec![
            StmtKind::Let { mutable: true, name: out.to_owned(), value: Expr::NoItems },
            StmtKind::For { pattern, source, body },
        ]
    }

    /// What `for` takes from the source.
    fn item(&self, made: &Comprehension) -> String {
        let is_plain = matches!(&made.source.ty, Type::List(item) if item.is_plain());
        let rust = self.plan.rust(made.item);

        let mut inside = std::iter::once(&made.element).chain(&made.conditions);
        let is_used = inside.any(|one| one.vars().contains(&made.item));
        match (is_used, is_plain || self.holds_references(&made.source)) {
            (false, _) => "_".to_owned(),
            (true, true) => format!("&{rust}"),
            (true, false) => rust,
        }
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
