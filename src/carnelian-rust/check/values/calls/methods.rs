//! Methods: those of the program, and those of the language.

use crate::check::checker::Checker;
use crate::check::crates::{traits_said, Written};
use crate::check::sharing::{Change, Step};
use crate::check::values::calls::arguments::many;
use crate::check::values::calls::forms::form;
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind};
use crate::source::Span;
use crate::syntax::tree;
use crate::syntax::write_value;
use crate::types::builtins::Method;
use crate::types::Type;

impl Checker {
    /// `of.name(args)`, which is `call`.
    pub fn method(&mut self, of: &tree::Expr, name: &tree::Name, how: Written) -> (ExprKind, Type) {
        let (args, call) = (how.args, how.call);
        let written = write_value(of);
        let of = self.value(of);
        if let Some(head) = self.method_of(&of.ty, &name.text) {
            self.is_of_this_file(&of.ty, name);
            return self.call_method((of, &written), &name.text, &head, how);
        }

        if let Some(what) = self.file_call(&of.ty, &name.text) {
            return self.call_on_file(of, what, how);
        }
        if self.is_no_way_for(&of.ty, name) {
            return self.not_called(args);
        }
        let is_of_rust = self.is_own_data(&of.ty) || matches!(of.ty, Type::Rust(_));
        if is_of_rust || !traits_said(&of.ty).is_empty() {
            return self.call_on_rust(of, name, how);
        }

        if let Some(at) = how.brackets {
            self.wrong(Kind::Type, at.span, format!("`{}` leaves no type open", name.text));
            return self.not_called(args);
        }

        match Method::named(&of.ty, &name.text) {
            Some(Method::Sort) => self.sort(of, &written, args, name.span),
            Some(method) if method.is_source() => {
                self.only_a_source(call, &format!("{written}.{}", name.text))
            }
            Some(method) => self.of_the_language(method, (of, &written), name, args, call.span),
            None => {
                self.no_attribute(&of, name);
                self.not_called(args)
            }
        }
    }

    /// A method of the language.
    fn of_the_language(
        &mut self,
        method: Method,
        (of, written): (Expr, &str),
        name: &tree::Name,
        args: &[tree::Arg],
        span: Span,
    ) -> (ExprKind, Type) {
        let form = form(method, &of.ty, args.len());
        let Some(args) = self.method_args(method, &form, name, args) else {
            return (ExprKind::Broken, form.gives);
        };
        if let Type::List(item) = &of.ty {
            if matches!(method, Method::Index | Method::Count | Method::Remove)
                && !self.has_equal(item)
            {
                let message = format!("`{}` needs items that can be compared with `==`", name.text);

                match item.as_ref() {
                    Type::Param(one) => self.wrong_type(
                        name.span,
                        message,
                        "say that it can",
                        format!("[{}: Equal]", one.name),
                    ),
                    _ => self.wrong(Kind::Type, name.span, message),
                }
            }
        }

        if method.changes() && self.need_place(&of) {
            self.change(&of, Change::Itself, written, of.span);
            match (method, args.last()) {
                (Method::Add | Method::Append | Method::Insert, Some(item)) => {
                    self.store(&of, &Step::Item, item)
                }
                (Method::Extend | Method::Update, Some(items)) => self.store_items(&of, items),
                (Method::Pop, _) if form.gives.can_change() => self.take_out(&of, span),
                _ => {}
            }
        }

        let kind = ExprKind::Method { method, of: Box::new(of), args };
        if method != Method::Decode {
            return (kind, form.gives);
        }

        // Not all bytes are a text.
        let made = Expr { kind, ty: form.gives, span };
        self.handled(made, &["ParseError".to_owned()], &format!("{written}.decode()"))
    }

    /// Checks argument count, names, and types for a method of the language.
    fn method_args(
        &mut self,
        method: Method,
        form: &crate::check::values::calls::forms::Form,
        name: &tree::Name,
        args: &[tree::Arg],
    ) -> Option<Vec<Expr>> {
        let bad_name = args.iter().find_map(|arg| {
            let label = arg.name.as_ref()?;
            (!(method == Method::SplitLines && label.text == "keepends")).then_some(label)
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
            // A list may come from anything that is gone through.
            let is_source = matches!(
                arg.value.kind,
                tree::ExprKind::Generator(_) | tree::ExprKind::Call { .. }
            );
            let is_whole = matches!(method, Method::Append | Method::Insert);
            if is_source && matches!(ty, Type::List(_)) && !is_whole {
                let list = self.as_list(&arg.value);
                return self.fits(list, ty, &name.text);
            }

            self.expected(&arg.value, ty, |given| {
                format!("`{}` takes {ty} here, and this is {given}", name.text)
            })
        });
        Some(checked.collect())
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

    /// `target += value`, where the target is a list.
    pub fn extended(&mut self, target: Expr, place: &tree::Expr, value: &tree::Expr) -> Expr {
        let (ty, span, written) = (target.ty.clone(), target.span, write_value(place));
        let value =
            self.expected(value, &ty, |given| format!("`{written}` is {ty}, and this is {given}"));

        self.change(&target, Change::Itself, &written, span);
        self.store_items(&target, &value);
        let (method, of) = (Method::Extend, Box::new(target));
        let kind = ExprKind::Method { method, of, args: vec![value] };
        Expr { kind, ty: Type::None, span }
    }
}
