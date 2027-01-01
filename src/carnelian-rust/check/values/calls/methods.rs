//! Methods: those of the program, and those of the language.

use crate::check::checker::Checker;
use crate::check::crates::{traits_said, Written};
use crate::check::values::calls::forms::form;
use crate::contracts::changes;
use crate::diagnostics::Kind;
use crate::program::{Ask, Expr, ExprKind, MethodKind};
use crate::source::Span;
use crate::syntax::{tree, write_value};
use crate::types::builtins::Method;
use crate::types::Type;

/// An explicit `None` asks for the optional value of a removed dictionary entry.
fn optional_pop<'a>(method: Method, ty: &Type, args: &'a [tree::Arg]) -> (Method, &'a [tree::Arg]) {
    if let (Method::Pop, Type::Dict(_, item), [_, last]) = (method, ty, args) {
        if last.name.is_none()
            && matches!(last.value.kind, tree::ExprKind::None)
            && !matches!(item.as_ref(), Type::Maybe(_) | Type::None)
        {
            return (Method::PopOptional, &args[..1]);
        }
    }
    (method, args)
}

impl Checker {
    /// `of.name(args)`, which is `call`.
    pub fn method(&mut self, of: &tree::Expr, name: &tree::Name, how: Written) -> (ExprKind, Type) {
        let written = write_value(of);
        let Some(of) = self.checked_receiver_value(of, name, how) else { return self.broken() };
        self.method_on(of, written, name, how)
    }

    /// The method on the checked receiver, including its narrowed type.
    pub(in crate::check::values) fn method_on(
        &mut self,
        of: Expr,
        written: String,
        name: &tree::Name,
        how: Written,
    ) -> (ExprKind, Type) {
        if let Some(result) = self.numeric_method(&of, &written, name, how) {
            return result;
        }
        if matches!(&of.ty, Type::Iterator(_)) {
            return self.iterator_method(of, name, how);
        }
        if self.unwrap_hint(&of, &written, &name.text, how) {
            return self.broken();
        }

        if let Some(head) = self.method_of(&of.ty, &name.text) {
            if head.method_kind == MethodKind::Property {
                return self.called_property(&written, name, how);
            }
            if !head.method_kind.on_instance() {
                return self.call_instance_associated(of, name, &head, how);
            }
            self.is_of_this_file(&of.ty, name);

            if head.rust_contract.is_some() {
                if let Some(call) = self.rust_default(&of, &name.text, how) {
                    return call;
                }
            }
            return self.call_method((of, &written), &name.text, &head, how);
        }

        if let Some(new) = of.ty.key().and_then(|key| crate::stdlib::member(key, &name.text)) {
            let why = format!("{} has no `{}`", of.ty, name.text);
            self.wrong_type(how.call.span, why, "use instead", format!("{written}{new}"));
            return self.not_called(how.args);
        }
        if let Some(ty) = self.field_type(&of.ty, &name.text) {
            if how.brackets.is_some() || matches!(ty.bare(), Type::Function(_)) {
                return self.call_field(of, name, ty, how);
            }
        }

        if let Some(call) = self.rust_default(&of, &name.text, how) {
            return call;
        }
        self.language_method(of, &written, name, how)
    }

    /// The checked receiver, including an iterator consumed by `count`.
    pub(in crate::check::values) fn checked_receiver_value(
        &mut self,
        of: &tree::Expr,
        name: &tree::Name,
        how: Written,
    ) -> Option<Expr> {
        if name.text == "count" || name.text == "collect" && how.wanted == Some(&Type::Str) {
            self.is_source = true;
        }
        let wanted = self.router_type(of, &name.text, how);
        let mut of = self.value_as(of, wanted.as_ref());

        if name.text == "count" && self.count_would_hide_errors(&of) {
            self.wrong(
                Kind::Type,
                name.span,
                "count would skip errors; use a loop and handle each error",
            );
            return None;
        }
        self.inner_shape(&mut of);
        Some(of)
    }

    /// Methods from a crate or the language after looking up the program's own definitions.
    fn language_method(
        &mut self,
        of: Expr,
        written: &str,
        name: &tree::Name,
        how: Written,
    ) -> (ExprKind, Type) {
        let (args, call) = (how.args, how.call);
        if let Some(what) = self.file_call(&of.ty, &name.text) {
            return self.call_on_file(of, what, how);
        }
        if self.is_no_way_for(&of.ty, name) {
            return self.not_called(args);
        }

        if let Some(result) =
            self.text_method(&of, name, how).or_else(|| self.collect_text(&of, name, how))
        {
            return result;
        }

        if let Some(result) = self.stream_method(&of, name, how) {
            return result;
        }
        if let Some(result) = self.parallel_method(&of, name, how) {
            return result;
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
            Some(Method::Sort) => self.sort(of, written, args, name.span),
            Some(method) if method.is_source() => {
                self.only_a_source(call, &format!("{written}.{}", name.text))
            }
            Some(method) => self.of_the_language(method, (of, written), name, args, call.span),
            None => {
                self.no_attribute(&of, name);
                self.not_called(args)
            }
        }
    }

    /// A receiver that will change while this method runs.
    fn changed_receiver(&mut self, method: Method, of: &Expr) {
        if changes(method, &of.ty) && self.need_place(of) {
            self.change(of, of.span);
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
        let before = self.found.len();
        let (method, args) = optional_pop(method, &of.ty, args);
        let mut form = form(method, &of.ty, args.len());
        if let Some(items) = self.feed_items(method, &of.ty, &form, name, args) {
            self.changed_receiver(method, &of);
            self.infer_method(&of, method, std::slice::from_ref(&items), &mut form.gives, before);
            let kind = ExprKind::Feed { method, of: Box::new(of), items: Box::new(items) };
            return (kind, form.gives);
        }

        let Some(mut args) = self.method_args(method, &of.ty, &form, name, args) else {
            return (ExprKind::Broken, form.gives);
        };

        if matches!(&of.ty, Type::Dict(_, v) if **v == Type::None)
            && matches!(method, Method::Get | Method::SetDefault)
            && args.len() == 1
        {
            args.push(Expr { kind: ExprKind::Nothing, ty: Type::None, span });
            form.gives = Type::None;
        }

        if matches!(method, Method::StartsWith | Method::EndsWith) {
            if let Type::Tuple(items) = &args[0].ty {
                return self.affixes(method, of, args[0].clone(), items.len());
            }
        }
        self.infer_method(&of, method, &args, &mut form.gives, before);

        if matches!(method, Method::Index | Method::Count | Method::Remove) {
            self.comparable_items(&of.ty, name);
        }

        self.changed_receiver(method, &of);

        let kind = ExprKind::Method { method, of: Box::new(of), args };
        if method != Method::Decode {
            return (kind, form.gives);
        }

        // Not all bytes are a text.
        let made = Expr { kind, ty: form.gives, span };
        self.handled(made, &["ParseError".to_owned()], &format!("{written}.decode()"))
    }

    /// A search for an item requires equality on the item type.
    fn comparable_items(&mut self, ty: &Type, name: &tree::Name) {
        let item = match ty {
            Type::List(item) => &**item,
            Type::Tuple(parts) if !parts.is_empty() => &parts[0],
            _ => return,
        };
        self.asks(item, Ask::Compared, name.span);
        if self.has_equal(item) {
            return;
        }

        let message = format!("`{}` needs items that can be compared with `==`", name.text);
        match item {
            Type::Param(one) => self.wrong_type(
                name.span,
                message,
                "say that it can",
                format!("[{}: Equal]", one.name),
            ),
            _ => self.wrong(Kind::Type, name.span, message),
        }
    }

    /// A repair for Rust extraction methods on optional or fallible calls.
    fn unwrap_hint(&mut self, of: &Expr, text: &str, method: &str, how: Written) -> bool {
        if !matches!(method, "unwrap" | "expect" | "unwrap_or") {
            return false;
        }
        let failed = matches!(of.kind, ExprKind::Broken)
            && self.found.last().is_some_and(|d| d.kind == Kind::Error && d.span == of.span);
        if failed {
            self.found.pop();
        } else if !matches!(of.ty, Type::Maybe(_)) {
            return false;
        }

        let why = if failed { "this call may fail" } else { "this may be None" };
        let message = format!("{why}; there is no `{method}` here");

        let (hint, write) = match (method, how.args) {
            ("unwrap_or", [arg]) if failed => {
                let default = write_value(&arg.value);
                let example = format!("try:\n    one = {text}\nexcept:\n    one = {default}");
                ("handle the error", example)
            }

            ("unwrap_or", [arg]) => {
                let default = write_value(&arg.value);
                let example =
                    format!("one = {text}\nvalue = one if one is not None else {default}");
                ("check for None", example)
            }
            _ => ("stop there", format!("{text} or stop")),
        };
        self.wrong_type(how.call.span, message, hint, write);
        true
    }

    /// `target += value`, where the target is a list.
    pub fn extended(&mut self, target: Expr, place: &tree::Expr, value: &tree::Expr) -> Expr {
        let (ty, span, written) = (target.ty.clone(), target.span, write_value(place));
        let value = if self.awaits_type(&target) {
            let given = self.value(value);
            self.infer_collection(&target, &given.ty, span);
            given
        } else {
            self.expected(value, &ty, |given| format!("`{written}` is {ty}, and this is {given}"))
        };

        self.change(&target, span);
        let (method, of) = (Method::Extend, Box::new(target));
        let kind = ExprKind::Method { method, of, args: vec![value] };
        Expr { kind, ty: Type::None, span }
    }
}
