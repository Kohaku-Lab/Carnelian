//! One-shot generator expressions. Only the outer source is evaluated at construction.

use super::Part;
use crate::check::checker::Checker;
use crate::diagnostics::Kind;
use crate::program::{Exit, Expr, ExprKind, Failing, Rescue, Role, Source, Stmt, StmtKind, VarId};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::builtins::Function;
use crate::types::{Signature, Type};

/// Source operands evaluated before creating the producer.
#[derive(Default)]
struct Ready {
    inputs: Vec<(VarId, Expr)>,
    errors: Vec<String>,
}

impl Checker {
    /// Whether an unhandled error belongs to the progress value currently being checked.
    pub fn in_generator(&self) -> bool {
        self.delayed.is_some() && self.callback_site == self.delayed
    }

    /// What can outlive the scope that made a generator expression.
    pub fn generator_capture(&mut self, var: VarId, changes: bool, span: Span) {
        let name = &self.vars[var].name;
        if self.vars[var].is_view {
            let why = "this borrow would cross a yield".to_owned();
            self.wrong_type(span, why, "keep a copy", format!("clone({name})"));
        } else if changes {
            let why = format!(
                "a stored iterator needs a value that stays the same, but looks at `{name}`"
            );
            self.wrong_type(span, why, "keep a separate name", format!("step = {name}"));
        }
    }

    /// A stored progress value with its own error and cancellation boundary.
    pub fn generator(
        &mut self,
        one: &tree::Comprehension,
        wanted: Option<&Type>,
        span: Span,
    ) -> (ExprKind, Type) {
        if one.together {
            let why = "a generator expression gives one item at a time".to_owned();
            self.wrong_type(span, why, "run a batch", "[f(x) together for x in xs]".to_owned());
        }
        let acquiring = std::mem::replace(&mut self.acquiring, true);
        let (mut source, part) = self.source(&one.each.source);
        self.acquiring = false;
        let mut ready = Ready::default();
        ready.acquire(self, &mut source);

        let item = match wanted {
            Some(Type::Iterator(sig)) => Some(&sig.gives),
            _ => None,
        };

        let delayed = self.delayed.replace(span.start);
        let yields = self.yields.replace(Type::Broken);
        let (mut kind, function) = self.closure(&[], &[], span, |checker| {
            checker.raises = ready.errors;
            checker.generate(one, (source, part), item, span)
        });
        self.yields = yields;
        self.delayed = delayed;
        self.acquiring = acquiring;

        let Type::Function(sig) = function else { return self.broken() };
        if let ExprKind::Closure(body) = &mut kind {
            body.yields = true;
        }
        self.prepare_sources(ready.inputs, Expr { kind, ty: sig.gives, span })
    }

    /// An earlier handle can need active cleanup before a progress value even exists.
    fn prepare_sources(&mut self, inputs: Vec<(VarId, Expr)>, mut inner: Expr) -> (ExprKind, Type) {
        let mut may_fail = false;
        for (var, value) in inputs.into_iter().rev() {
            let release = match &value.ty {
                Type::Iterator(sig) if may_fail && sig.raises.is_empty() => {
                    Some(Failing { errors: Vec::new(), how: Rescue::Pass, exit: Exit::Caller })
                }
                Type::Iterator(sig) if may_fail => {
                    self.failures(&value, &sig.raises, "closing an earlier iterator")
                }
                _ => None,
            };

            value.walk(&mut |e| {
                may_fail |= match &e.kind {
                    ExprKind::Handled { how, .. } | ExprKind::Leave(how, _) => {
                        !matches!(how, Rescue::Stop)
                    }

                    ExprKind::Comprehension(m) | ExprKind::SetComprehension(m) => {
                        m.each.source.may_fail()
                    }
                    ExprKind::DictComprehension(m) => m.each.source.may_fail(),
                    _ => false,
                };
            });

            let (ty, span) = (inner.ty.clone(), inner.span);
            let kind = ExprKind::Acquire {
                var,
                value: Box::new(value),
                body: Box::new(inner),
                release: release.map(Box::new),
            };
            inner = Expr { kind, ty, span };
        }
        (inner.kind, inner.ty)
    }

    /// Conditions, inner clauses and the item run in the new producer.
    fn generate(
        &mut self,
        one: &tree::Comprehension,
        source: (Source, Part),
        wanted: Option<&Type>,
        span: Span,
    ) -> (Vec<Stmt>, Option<Expr>, Type) {
        let (each, item) = self.clauses_of(&one.each, span, source, &|checker| match wanted {
            Some(ty) => {
                checker.expected(&one.element, ty, |got| format!("expected {ty}, got {got}"))
            }
            None => checker.value(&one.element),
        });
        let gives = wanted.cloned().unwrap_or_else(|| item.ty.clone());
        if gives == Type::None || wanted.is_none() && matches!(item.kind, ExprKind::Nothing) {
            let why = "nothing says what the iterator gives".to_owned();
            self.wrong_type(span, why, "write the item type", "g: Iterator[int | None]".to_owned());
        }

        let body = vec![Stmt { span: item.span, kind: StmtKind::Yield(item) }];
        let kind = StmtKind::For { each: Box::new(each), body };
        let raises = self.raises.clone();
        let failure = self.callback_failure(&raises, span);
        let sig = Signature { takes: Vec::new(), gives, raises, failure };
        (vec![Stmt { kind, span }], None, Type::Iterator(Box::new(sig)))
    }
}

impl Ready {
    /// Keeps source operands in evaluation order, not the names that supplied them.
    fn acquire(&mut self, checker: &mut Checker, source: &mut Source) {
        match source {
            Source::Zip(parts, strict) => {
                parts.iter_mut().for_each(|p| self.acquire(checker, p));
                strict.iter_mut().for_each(|flag| self.keep(checker, flag));
            }
            Source::Reversed(of) => {
                self.acquire(checker, of);
                if let Source::List(list) = of.as_ref() {
                    *source = self.backwards(checker, list);
                }
            }
            Source::Backward { .. } => {}

            Source::Applied(made) => self.acquire(checker, &mut made.each.source),
            Source::Enumerate { of, from } => {
                self.acquire(checker, of);
                if let Some(start) = from {
                    self.keep(checker, start);
                }
            }

            Source::Range { from, to, step } => {
                let parts = [from.as_deref_mut(), Some(to.as_mut()), step.as_deref_mut()];
                for part in parts.into_iter().flatten() {
                    self.keep(checker, part);
                }
            }

            Source::Iter { of, fails, .. } => {
                for error in fails.iter().flat_map(|f| &f.errors) {
                    if !self.errors.contains(error) {
                        self.errors.push(error.clone());
                    }
                }
                self.keep(checker, of);
            }

            Source::List(of)
            | Source::Bytes(of)
            | Source::Chars(of)
            | Source::Set(of)
            | Source::Items(of)
            | Source::Values(of)
            | Source::Keys(of) => self.keep(checker, of),

            Source::Rust { of, .. } => {
                let why = "collect this source before storing an iterator";
                checker.wrong(Kind::Type, of.span, why);
            }
        }
    }

    /// The index just past the last item when the reverse walk starts.
    fn backwards(&mut self, checker: &mut Checker, list: &Expr) -> Source {
        let kind = ExprKind::Builtin { function: Function::Len, args: vec![list.clone()] };
        let mut count = Expr { kind, ty: Type::Int, span: list.span };
        self.keep(checker, &mut count);
        Source::Backward { list: list.clone(), count }
    }

    /// Introduces a fresh binding even for a name that could later be reassigned.
    fn keep(&mut self, checker: &mut Checker, value: &mut Expr) {
        if matches!(value.kind, ExprKind::Int(_)) {
            return;
        }
        if value.root().is_some_and(|id| checker.vars[id].is_view) {
            checker.wrong(
                Kind::Type,
                value.span,
                "this borrow would cross a yield; clone the input",
            );
        }

        let var = checker.variable("source", value.ty.clone(), Role::Waiting, value.span);
        let local = checker.local(var, value.span);
        self.inputs.push((var, std::mem::replace(value, local)));
    }
}
