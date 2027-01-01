//! Argument checking for built-in methods of the language.

use crate::check::checker::Checker;
use crate::check::values::calls::counts::many;
use crate::check::values::calls::forms::{accepts_keyword, Form};
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind};
use crate::syntax::tree;
use crate::types::builtins::{Function, Method};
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
            if matches!(of_ty, Type::Set(_)) && method == Method::Update {
                return self.set_update_arg(&arg.value, of_ty, ty, &name.text);
            }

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

            if method == Method::Extend && matches!(ty, Type::List(item) if **item == Type::Broken)
            {
                return self.as_list(&arg.value);
            }

            // A list may come from anything that is gone through.
            let is_source = matches!(
                arg.value.kind,
                tree::ExprKind::Generator(_) | tree::ExprKind::Call { .. }
            );
            let is_whole = matches!(method, Method::Append | Method::Insert);

            let bytes = method == Method::Join
                && *of_ty == Type::Bytes
                && matches!(self.seen_type_of(&arg.value), Some(Type::Iterator(_)));
            if (is_source || bytes) && matches!(ty, Type::List(_)) && !is_whole {
                let list = self.as_list(&arg.value);
                return self.fits(list, ty, &name.text);
            }

            let numbers = self.numbers;
            self.expected(&arg.value, ty, |given| {
                format!(
                    "`{}` takes {} here, and this is {}",
                    name.text,
                    numbers.shown(ty),
                    numbers.shown(given)
                )
            })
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

    /// A method that reads a generator expression or a stored iterator one item at a time.
    pub(super) fn feed_items(
        &mut self,
        method: Method,
        of: &Type,
        form: &Form,
        name: &tree::Name,
        args: &[tree::Arg],
    ) -> Option<Expr> {
        let [tree::Arg { name: None, value }] = args else { return None };
        if !(matches!(method, Method::Extend | Method::Update)
            || method == Method::Join && *of == Type::Str)
        {
            return None;
        }
        if !matches!(value.kind, tree::ExprKind::Generator(_))
            && !matches!(self.seen_type_of(value), Some(Type::Iterator(_)))
        {
            return None;
        }

        let expected = form.takes.first()?;
        let input = if matches!(of, Type::Dict(..)) {
            let (kind, ty) = self.new_dict(value, Some(of), value.span);
            Expr { kind, ty, span: value.span }
        } else {
            self.as_list(value)
        };
        if matches!(expected, Type::List(item) if **item == Type::Broken) {
            return Some(input);
        }
        Some(self.fits(input, expected, &name.text))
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

    /// Checks the argument of `s.update(other)`, which may be a set, a list, or an iterable.
    fn set_update_arg(&mut self, value: &tree::Expr, set: &Type, list: &Type, name: &str) -> Expr {
        let is_empty_set = matches!(
            &value.kind,
            tree::ExprKind::Call { callee, args }
                if args.is_empty()
                    && matches!(&callee.kind, tree::ExprKind::Name(n) if self.builtin_named(n) == Some(Function::Set))
        );
        if is_empty_set {
            return self.value_as(value, Some(set));
        }

        let is_source =
            matches!(value.kind, tree::ExprKind::Generator(_) | tree::ExprKind::Call { .. });
        if is_source {
            let items = self.as_list(value);
            return self.fits(items, list, name);
        }

        let is_empty_list = matches!(&value.kind, tree::ExprKind::List(items) if items.is_empty());
        let wanted = if is_empty_list { list } else { set };
        let one = self.value_as(value, Some(wanted));
        if one.ty == Type::Broken || set.takes(&one.ty) || list.takes(&one.ty) {
            return one;
        }

        let message = format!("`{name}` takes {set} or {list} here, and this is {}", one.ty);
        self.wrong(Kind::Type, one.span, message);
        self.broken_at(one.span)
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
