//! Methods: those of the program, and those of the language.

use crate::check::checker::Checker;
use crate::check::crates::{traits_said, Written};
use crate::check::sharing::{Change, Step};
use crate::check::values::calls::forms::form;
use crate::contracts::changes;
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
        let written = write_value(of);
        let mut of = self.value(of);
        self.inner_shape(&mut of);
        if self.unwrap_hint(&of, &written, &name.text, how) {
            return self.broken();
        }

        if let Some(head) = self.method_of(&of.ty, &name.text) {
            if head.method_kind != crate::program::MethodKind::Instance {
                return self.call_instance_associated(of, name, &head, how);
            }
            self.is_of_this_file(&of.ty, name);
            if self.by_steps && head.rust_contract.is_some() {
                if let Some(call) = self.rust_default(&of, &name.text, how) {
                    return call;
                }
            }
            return self.call_method((of, &written), &name.text, &head, how);
        }

        if let Some(ty) = self.field_type(&of.ty, &name.text) {
            if how.brackets.is_some() || matches!(ty, Type::Function(_)) {
                return self.call_field(of, name, ty, how);
            }
        }

        if let Some(call) = self.rust_default(&of, &name.text, how) {
            return call;
        }
        self.language_method(of, &written, name, how)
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
        let mut form = form(method, &of.ty, args.len());
        let Some(args) = self.method_args(method, &of.ty, &form, name, args) else {
            return (ExprKind::Broken, form.gives);
        };
        self.infer_method(&of, method, &args, &mut form.gives, before);

        let item = match &of.ty {
            Type::List(item) => Some(&**item),
            Type::Tuple(parts) => parts.first(),
            _ => None,
        };
        if let Some(item) = item {
            if matches!(method, Method::Index | Method::Count | Method::Remove)
                && !self.has_equal(item)
            {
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
        }

        if changes(method, &of.ty) && self.need_place(&of) {
            let change = match method {
                Method::Remove | Method::Pop | Method::PopItem | Method::Discard => Change::Removal,
                _ => Change::Itself,
            };
            self.change(&of, change, written, of.span);
            self.note_method_change(method, &of, &args, &form.gives, span);
        }

        let kind = ExprKind::Method { method, of: Box::new(of), args };
        if method != Method::Decode {
            return (kind, form.gives);
        }

        // Not all bytes are a text.
        let made = Expr { kind, ty: form.gives, span };
        self.handled(made, &["ParseError".to_owned()], &format!("{written}.decode()"))
    }

    /// Records sharing updates for a mutating method of the language.
    fn note_method_change(
        &mut self,
        method: Method,
        of: &Expr,
        args: &[Expr],
        gives: &Type,
        span: Span,
    ) {
        match (method, args.last()) {
            (Method::Add | Method::Append | Method::Insert, Some(item)) => {
                let before = self.found.len();
                self.store(of, &Step::Item, item);
                if self.found.len() > before && method == Method::Append {
                    self.suggest_move(of, item);
                }
            }

            (Method::SetDefault, _) => {
                if let Some(key) = args.first().filter(|key| key.ty.can_change()) {
                    self.store(of, &Step::Key, key);
                }
                if let Some(default) = args.get(1) {
                    self.store(of, &Step::Item, default);
                }
            }

            (Method::Extend | Method::Update | Method::SymmetricDifferenceUpdate, Some(items)) => {
                self.store_items(of, items);
                if matches!(&of.ty, Type::Dict(key, _) if key.can_change()) {
                    self.store_keys(of, items);
                }
            }

            (Method::Pop, _) if gives.can_change() => self.take_out(of, args.get(1), span),
            (Method::PopItem, _) if gives.can_change() => self.take_entry(of, gives, span),
            _ => {}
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
                (
                    "handle the error",
                    format!("try:\n    one = {text}\nexcept:\n    one = {default}"),
                )
            }

            ("unwrap_or", [arg]) => {
                let default = write_value(&arg.value);
                (
                    "check for None",
                    format!("one = {text}\nvalue = one if one is not None else {default}"),
                )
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

        self.change(&target, Change::Itself, &written, span);
        self.store_items(&target, &value);
        let (method, of) = (Method::Extend, Box::new(target));
        let kind = ExprKind::Method { method, of, args: vec![value] };
        Expr { kind, ty: Type::None, span }
    }
}
