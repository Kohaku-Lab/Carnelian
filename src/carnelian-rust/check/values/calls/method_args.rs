//! Argument checking for built-in methods of the language.

use crate::check::checker::Checker;
use crate::check::values::calls::counts::many;
use crate::check::values::calls::forms::{accepts_keyword, Form};
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind};
use crate::syntax::tree;
use crate::types::builtins::Method;
use crate::types::Type;

impl Checker {
    /// Checks argument count, names, and types for a method of the language.
    pub(super) fn method_args(
        &mut self,
        method: Method,
        of_ty: &Type,
        form: &Form,
        name: &tree::Name,
        args: &[tree::Arg],
    ) -> Option<Vec<Expr>> {
        if let Some(split_max) = self.maxsplit_only(method, of_ty, name, args) {
            return Some(split_max);
        }

        let bad_name = args.iter().enumerate().find_map(|(at, arg)| {
            let label = arg.name.as_ref()?;
            (!accepts_keyword(method, at, &label.text)).then_some(label)
        });

        if form.takes.len() != args.len() || bad_name.is_some() {
            let (wanted, given) = (many(form.takes.len()), many(args.len()));
            let message = match bad_name {
                Some(label) => format!("`{}` takes no `{}`", name.text, label.text),
                None => format!("`{}` takes {wanted}, and gets {given}", name.text),
            };
            self.wrong_type(name.span, message, "how it is written", form.written.to_owned());
            self.not_called(args);
            return None;
        }

        let checked = args.iter().zip(&form.takes).map(|(arg, ty)| {
            if matches!(method, Method::StartsWith | Method::EndsWith) {
                let value = self.value_as(&arg.value, Some(ty));
                let fits = match &value.ty {
                    Type::Tuple(parts) => parts.iter().all(|part| ty.takes(part)),
                    one => ty.takes(one),
                };
                if !fits {
                    let message = format!("`{}` takes {ty} or a tuple of {ty}", name.text);
                    self.wrong(Kind::Type, value.span, message);
                }
                return value;
            }

            let numbers = self.numbers;
            let differs = |given: &Type| {
                format!(
                    "`{}` takes {} here, and this is {}",
                    name.text,
                    numbers.shown(ty),
                    numbers.shown(given)
                )
            };
            if matches!(method, Method::Extend | Method::Join | Method::Update) {
                if matches!(ty, Type::Dict(..)) {
                    return self.update_pairs(&arg.value, ty, &name.text);
                }
                if matches!(ty, Type::List(_)) {
                    let same_set = |given: &Type| matches!(of_ty, Type::Set(_)) && of_ty == given;
                    return self.items_for(&arg.value, Some(ty), same_set);
                }
            }
            self.expected(&arg.value, ty, differs)
        });
        Some(checked.collect())
    }

    /// Evaluate a tuple once, then compare individual parts until one matches.
    pub(super) fn affixes(
        &mut self,
        method: Method,
        of: Expr,
        choices: Expr,
        count: usize,
    ) -> (ExprKind, Type) {
        let span = choices.span;
        self.held_once("text", of, |checker, text| {
            let (kind, ty) = checker.held_once("choices", choices, |_, parts| {
                let test = |at| {
                    let kind = ExprKind::Part { of: Box::new(parts.clone()), at };
                    let args = vec![Expr { kind, ty: text.ty.clone(), span }];
                    let kind = ExprKind::Method { method, of: Box::new(text.clone()), args };
                    Expr { kind, ty: Type::Bool, span }
                };

                (0..count)
                    .map(test)
                    .reduce(|a, b| {
                        let op = tree::Logic::Or;
                        let kind = ExprKind::Logic { op, left: Box::new(a), right: Box::new(b) };
                        Expr { kind, ty: Type::Bool, span }
                    })
                    .unwrap_or(Expr { kind: ExprKind::Bool(false), ty: Type::Bool, span })
            });
            Expr { kind, ty, span }
        })
    }

    /// Stream lazy inputs; the receiver must not change while an eager input is still being built.
    pub(super) fn feeds(
        &self,
        method: Method,
        of: &Type,
        items: &Expr,
        written: &[tree::Arg],
    ) -> bool {
        if !(matches!(method, Method::Extend | Method::Update)
            || method == Method::Join && *of == Type::Str)
        {
            return false;
        }
        let source = match &items.kind {
            ExprKind::Comprehension(made) => &made.each.source,
            ExprKind::DictComprehension(made) => &made.each.source,
            _ => return false,
        };
        let result = &written[0].value.kind;
        if matches!(result, tree::ExprKind::Comprehension(_) | tree::ExprKind::DictComprehension(_))
        {
            return false;
        }
        matches!(result, tree::ExprKind::Generator(_))
            || matches!(
                source,
                crate::program::Source::Iter { .. } | crate::program::Source::Range { .. }
            )
    }

    /// A mapping updates by key; other sources give one pair at a time.
    fn update_pairs(&mut self, value: &tree::Expr, expected: &Type, name: &str) -> Expr {
        let (kind, ty) = self.new_dict(value, Some(expected), value.span);
        let items = match kind {
            ExprKind::Builtin { function: crate::types::builtins::Function::Dict, mut args } => {
                args.remove(0)
            }
            kind => Expr { kind, ty, span: value.span },
        };
        self.fits(items, expected, name)
    }

    /// Rewrites `split(maxsplit=n)` / `rsplit(maxsplit=n)` into `(None, n)`.
    fn maxsplit_only(
        &mut self,
        method: Method,
        of_ty: &Type,
        name: &tree::Name,
        args: &[tree::Arg],
    ) -> Option<Vec<Expr>> {
        if !matches!(method, Method::Split | Method::Rsplit) {
            return None;
        }
        let [arg] = args else { return None };
        if !arg.name.as_ref().is_some_and(|label| label.text == "maxsplit") {
            return None;
        }

        let max = self.expected(&arg.value, &Type::Int, |given| {
            format!("`{}` takes int here, and this is {given}", name.text)
        });
        let none = Expr { kind: ExprKind::Nothing, ty: of_ty.clone().or_none(), span: name.span };
        Some(vec![none, max])
    }

    /// A list that a method takes, where `ty` is needed.
    fn fits(&mut self, list: Expr, ty: &Type, name: &str) -> Expr {
        if ty.takes(&list.ty) {
            return list;
        }

        let message = format!("`{name}` takes {ty} here, and this is {}", list.ty);
        self.wrong(Kind::Type, list.span, message);
        self.broken_at(list.span)
    }
}
