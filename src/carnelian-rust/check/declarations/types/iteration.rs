//! What an iterator gives and when its errors are possible.

use crate::check::checker::Checker;
use crate::diagnostics::Kind;
use crate::program::{Param, StmtKind};
use crate::source::Span;
use crate::syntax::tree::{self, Name, TypeName};
use crate::types::{Signature, Type};

/// Whether a function gives its results one by one, with `yield`.
fn producing(function: &tree::Function) -> bool {
    function.gives.as_ref().is_some_and(TypeName::yields)
}

impl Checker {
    /// The concrete type of a stored iterator.
    pub fn iterator_type(&mut self, written: &TypeName, raises: &[Name]) -> Type {
        let [item] = written.args.as_slice() else {
            let message = "an iterator says what it gives".to_owned();
            self.wrong_type(written.name.span, message, "one type", "Iterator[str]".to_owned());
            return Type::Broken;
        };
        if item.is_view {
            self.wrong(Kind::Type, item.name.span, "a yield cannot lend a view; leave out `view`");
            return Type::Broken;
        }

        let (gives, _) = self.result_type(item);
        let raises = self.raised(raises);
        let failure = self.callback_failure(&raises, written.name.span);
        let signature = Signature { takes: Vec::new(), gives, raises, failure };
        Type::Iterator(Box::new(signature))
    }

    /// What a function with a `yield` gives: an iterator that has the errors, and nothing that fails itself.
    pub fn factory_result(
        &mut self,
        function: &tree::Function,
        mut ty: Type,
        params: &[Param],
    ) -> (Type, Vec<String>) {
        let raises = self.raised(&function.raises);
        if !producing(function) {
            return (ty, raises);
        }

        let span = function.name.span;
        if function.is_async {
            self.wrong(
                Kind::Type,
                span,
                "a yielding function cannot await yet; move await to the consumer",
            );
        }

        for param in params.iter().filter(|p| p.is_view) {
            let why = "this borrow would cross a yield; keep a handle or clone the input";
            let write = format!("{}: {}", param.name, param.ty);
            self.wrong_type(param.span.unwrap_or(span), why.to_owned(), "take the value", write);
        }

        if let Type::Iterator(one) = &mut ty {
            one.failure = self.named_failure(&raises, span, Some(&function.name.text));
            one.raises = raises;
        }
        (ty, Vec::new())
    }

    /// Prepares the check of its body, which gives items and returns no value.
    pub fn prepare_producer(&mut self, function: &tree::Function, result: &Type) {
        if producing(function) {
            if let Type::Iterator(one) = result {
                self.yields = Some(one.gives.clone());
                self.raises = one.raises.clone();
                self.gives = Type::None;
            }
        }
    }

    /// A `yield`, with the type of the item that the function gives.
    pub fn yield_item(&mut self, value: &tree::Expr, span: Span) -> StmtKind {
        let Some(item) = self.yields.clone() else {
            let ty = self.value(value).ty;
            let (why, wanted) = match &self.gives {
                Type::Iterator(sig) => (
                    format!(
                        "a yielding function uses `-> yield {}`, not `-> Iterator[{}]`",
                        sig.gives, sig.gives
                    ),
                    sig.gives.clone(),
                ),
                _ => ("a function that yields says so in its first line".to_owned(), ty),
            };

            self.wrong_type(span, why, "say what it gives", format!("-> yield {wanted}"));
            return StmtKind::Pass;
        };

        let value =
            self.expected(value, &item, |given| format!("expected to yield {item}, got {given}"));
        self.invalidate_all_fields();
        self.leaves(0);
        StmtKind::Yield(value)
    }
}

/// Whether any statement inside `lines` is a `yield`.
pub fn has_yield(lines: &[tree::Stmt]) -> bool {
    lines.iter().any(|line| match &line.kind {
        tree::StmtKind::Yield(_) => true,
        tree::StmtKind::If { branches, otherwise } => {
            branches.iter().any(|(_, body)| has_yield(body)) || has_yield(otherwise)
        }

        tree::StmtKind::For { body, .. }
        | tree::StmtKind::While { body, .. }
        | tree::StmtKind::With { body, .. }
        | tree::StmtKind::Together(body) => has_yield(body),

        tree::StmtKind::Try { body, handlers, otherwise, finally } => {
            has_yield(body)
                || handlers.iter().any(|one| has_yield(&one.body))
                || has_yield(otherwise)
                || has_yield(finally)
        }

        tree::StmtKind::Match { arms, .. } => arms.iter().any(|arm| has_yield(&arm.body)),
        _ => false,
    })
}
