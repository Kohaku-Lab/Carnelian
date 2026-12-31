//! What an iterator gives and when its errors are possible.

use crate::check::checker::Checker;
use crate::diagnostics::Kind;
use crate::program::{Param, StmtKind};
use crate::source::Span;
use crate::syntax::tree::{self, Name, TypeForm, TypeName};
use crate::types::{Signature, Type};

/// Whether a function produces its results on demand.
fn producing(function: &tree::Function) -> bool {
    function
        .gives
        .as_ref()
        .is_some_and(|ty| matches!(ty.form, TypeForm::Iteration { yields: true, .. }))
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

    /// A factory is infallible. Its producer holds the parameters for as long as it lives.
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

    /// The body of a factory returns no value and can raise the iteration errors.
    pub fn prepare_producer(&mut self, function: &tree::Function, result: &Type) {
        if producing(function) {
            if let Type::Iterator(one) = result {
                self.yields = Some(one.gives.clone());
                self.raises = one.raises.clone();
                self.gives = Type::None;
            }
        }
    }

    /// One pause, with the item type of the enclosing factory.
    pub fn yield_item(&mut self, value: &tree::Expr, span: Span) -> StmtKind {
        let Some(item) = self.yields.clone() else {
            let ty = self.value(value).ty;
            let why = "a function that yields says so in its first line".to_owned();
            self.wrong_type(span, why, "say what it gives", format!("-> yield {ty}"));
            return StmtKind::Pass;
        };
        let value =
            self.expected(value, &item, |given| format!("expected to yield {item}, got {given}"));
        self.invalidate_all_fields();
        self.leaves(0);
        StmtKind::Yield(value)
    }
}
