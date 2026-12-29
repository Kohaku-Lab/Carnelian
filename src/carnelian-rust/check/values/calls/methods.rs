//! Methods: those of the program, and those of the language.

use crate::check::checker::Checker;
use crate::check::crates::{traits_said, Written};
use crate::check::sharing::{Change, Step};
use crate::check::values::calls::counts::many;
use crate::check::values::calls::forms::form;
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind};
use crate::source::Span;
use crate::syntax::tree;
use crate::syntax::write_value;
use crate::types::builtins::{Function, Method};
use crate::types::Type;

impl Checker {
    /// `of.name(args)`, which is `call`.
    pub fn method(&mut self, of: &tree::Expr, name: &tree::Name, how: Written) -> (ExprKind, Type) {
        let (args, call) = (how.args, how.call);
        let written = write_value(of);
        let of = self.value(of);
        if let Some(head) = self.method_of(&of.ty, &name.text) {
            if head.method_kind != crate::program::MethodKind::Instance {
                return self.call_instance_associated(of, name, &head, how);
            }
            self.is_of_this_file(&of.ty, name);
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
        let before = self.found.len();
        let mut form = form(method, &of.ty, args.len());
        let Some(args) = self.method_args(method, &of.ty, &form, name, args) else {
            return (ExprKind::Broken, form.gives);
        };
        self.infer_method(&of, method, &args, &mut form.gives, before);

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

        if method == Method::Append && self.append_to_entry(&of, &args[0], written) {
            return (ExprKind::Method { method, of: Box::new(of), args }, form.gives);
        }
        if method.changes() && self.need_place(&of) {
            self.change(&of, Change::Itself, written, of.span);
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

    /// Checks the change to the stored list in `d.setdefault(k, []).append(x)`.
    fn append_to_entry(&mut self, of: &Expr, item: &Expr, written: &str) -> bool {
        let ExprKind::Method { method: Method::SetDefault, of: dict, args } = &of.kind else {
            return false;
        };
        let [key, default] = args.as_slice() else { return false };
        if !matches!(&default.kind, ExprKind::List(values) if values.is_empty()) {
            return false;
        }

        if item.does_something() || !item.vars().is_disjoint(&dict.vars()) {
            let message =
                "the appended value may need the dict while its entry is changing".to_owned();
            self.wrong_type(
                item.span,
                message,
                "give the item a name first",
                "item = ...".to_owned(),
            );
            return true;
        }

        let kind = ExprKind::Entry { of: dict.clone(), key: Box::new(key.clone()) };
        let place = Expr { kind, ty: of.ty.clone(), span: of.span };
        if self.need_place(&place) {
            self.change(&place, Change::Itself, written, of.span);
            self.store(&place, &Step::Item, item);
        }
        true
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
                self.store(of, &Step::Item, item);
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

    /// Checks argument count, names, and types for a method of the language.
    fn method_args(
        &mut self,
        method: Method,
        of_ty: &Type,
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
            if matches!(of_ty, Type::Set(_)) && method == Method::Update {
                return self.set_update_arg(&arg.value, of_ty, ty, &name.text);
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
