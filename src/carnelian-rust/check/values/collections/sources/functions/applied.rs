//! Applying a function or testing a condition on each item of a source.

use crate::check::checker::Checker;
use crate::check::values::collections::sources::Part;
use crate::program::{ExprKind, Source};
use crate::syntax::tree::{Arg, Comprehension, Each, Expr, ExprKind as Written, Name, Pattern};
use crate::types::Type;

impl Checker {
    /// Checks the single-item function and the source that supplies it.
    pub(in crate::check::values::collections::sources) fn applied(
        &mut self,
        call: &Expr,
        args: &[Arg],
        filter: bool,
    ) -> (Source, Part) {
        let form = if filter { "filter(test, xs)" } else { "map(f, xs)" };
        let wrong = || (Source::Zip(Vec::new(), None), Part::new(Type::Broken));
        let [function, source] = args else {
            let message = "a function and a source are needed".to_owned();
            self.wrong_type(call.span, message, "how it is written", form.to_owned());
            return wrong();
        };

        let Some(one) = self.applied_item(&function.value, &source.value, filter) else {
            let message = "expected a function of one item".to_owned();
            self.wrong_type(function.value.span, message, "how it is written", form.to_owned());
            return wrong();
        };
        let (kind, _) = self.comprehension(&one, None, call.span);
        let ExprKind::Comprehension(made) = kind else { return wrong() };
        let ty = made.element.ty.clone();

        let changes = matches!(&function.value.kind, Written::Lambda(one) if one.params.iter().any(|p| p.mode == crate::program::Mode::Mutable));
        let mut unsafe_body = changes || made.each.source.may_fail();
        for value in made.each.conditions.iter().chain([&made.element]) {
            if value.waits() {
                let message = "an iterator adapter cannot wait for a result".to_owned();
                let example = if filter {
                    "[x for x in xs if await test(x)]"
                } else {
                    "[await f(x) for x in xs]"
                };
                self.wrong_type(value.span, message, "write a comprehension", example.to_owned());
                return wrong();
            }

            unsafe_body |= !value.changed_vars().is_empty();
            value.walk(&mut |part| {
                unsafe_body |= matches!(part.kind, ExprKind::Handled { .. });
            });
        }

        if unsafe_body || ty.can_change() || ty == Type::None {
            let message =
                "an iterator adapter needs a read-only function giving an immutable value"
                    .to_owned();
            self.wrong_type(
                call.span,
                message,
                "write a comprehension",
                "[f(x) for x in xs]".to_owned(),
            );
        }
        (Source::Applied(made), Part::new(ty))
    }

    /// The operation for one item and the name it has inside the function.
    fn applied_item(&self, function: &Expr, source: &Expr, filter: bool) -> Option<Comprehension> {
        let span = function.span;
        let mut text = "item".to_owned();
        while self.names.contains_key(&text)
            || matches!(&function.kind, Written::Name(f) if f == &text)
        {
            text.push('_');
        }
        let mut name = Name { text, span };
        let item = |name: &Name| Expr { kind: Written::Name(name.text.clone()), span };

        let body = match &function.kind {
            Written::Lambda(lambda) => {
                name = lambda.item_name()?.clone();
                lambda.value.clone()
            }

            Written::None if filter => item(&name),
            Written::Name(_) => {
                let callee = Box::new(function.clone());
                let args = vec![Arg { name: None, value: item(&name) }];
                Expr { kind: Written::Call { callee, args }, span }
            }
            _ => return None,
        };

        let (element, conditions) =
            if filter { (item(&name), vec![body]) } else { (body, Vec::new()) };
        let each =
            Each { target: Pattern::Name(name), source: source.clone(), conditions, next: None };
        Some(Comprehension { together: false, element, each })
    }
}
