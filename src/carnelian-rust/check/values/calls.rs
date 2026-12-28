//! Calls: what is called, and whether it gets what it takes.

use crate::check::checker::{Checker, Head};
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::Type;

impl Checker {
    /// A call of `callee`.
    pub fn call(
        &mut self,
        callee: &tree::Expr,
        args: &[tree::Expr],
        span: Span,
    ) -> (ExprKind, Type) {
        let args: Vec<Expr> = args.iter().map(|one| self.value(one)).collect();

        let Some((function, head)) = self.called(callee) else {
            return self.broken();
        };
        self.right_count(&function, &head, args.len(), span);
        self.right_types(&head, &args);

        (ExprKind::Call { function, args }, head.gives)
    }

    /// The function that is called, unless there is none.
    fn called(&mut self, callee: &tree::Expr) -> Option<(String, Head)> {
        let tree::ExprKind::Name(name) = &callee.kind else {
            self.wrong(Kind::Type, callee.span, "only a function can be called");
            return None;
        };

        if self.locals.contains_key(name) {
            let message = format!("`{name}` is a value here, and only a function can be called");
            self.wrong(Kind::Type, callee.span, message);
            return None;
        }

        let head = self.heads.get(name).cloned();
        if head.is_none() {
            let known = self.heads.clone();
            let message = format!("there is no function `{name}`");
            self.unknown(callee.span, message, name, known.keys().map(String::as_str));
        }
        head.map(|head| (name.clone(), head))
    }

    /// Checks how many values a call gives.
    fn right_count(&mut self, name: &str, head: &Head, given: usize, span: Span) {
        let wanted = head.params.len();
        if given == wanted {
            return;
        }

        let params: Vec<String> =
            head.params.iter().map(|one| format!("{}: {}", one.name, one.ty)).collect();
        let message = format!("`{name}` takes {}, and gets {}", many(wanted), many(given));
        self.wrong_type(span, message, "what it takes", format!("{name}({})", params.join(", ")));
    }

    /// Checks that each value is what its parameter takes.
    fn right_types(&mut self, head: &Head, args: &[Expr]) {
        for (param, value) in head.params.iter().zip(args) {
            if !param.ty.takes(&value.ty) {
                let message = format!("`{}` is {}, and this is {}", param.name, param.ty, value.ty);
                self.wrong(Kind::Type, value.span, message);
            }
        }
    }
}

/// How many values, in words.
fn many(count: usize) -> String {
    match count {
        0 => "nothing".to_owned(),
        1 => "1 value".to_owned(),
        _ => format!("{count} values"),
    }
}
