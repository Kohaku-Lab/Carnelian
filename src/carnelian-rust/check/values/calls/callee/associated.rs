//! Calls of `@staticmethod`, `@classmethod`, and `cls(...)`.

use crate::check::checker::{Checker, Head};
use crate::check::crates::Written;
use crate::check::declarations::Choice;
use crate::check::values::calls::forms::replaced_method;
use crate::check::values::calls::Given;
use crate::program::{Expr, ExprKind, MethodKind, StaticCall};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::{short, Type};

impl Checker {
    /// `cls(...)` inside a `@classmethod` body.
    pub fn call_cls(&mut self, owner: &str, span: Span, written: Written) -> (ExprKind, Type) {
        if self.enums.contains_key(owner) {
            let short_name = short(owner);
            let message = format!("`{short_name}` is an enum, so `cls(...)` cannot make one");
            self.wrong_type(span, message, "name one of its variants", "cls.Variant(...)".into());
            return self.not_called(written.args);
        }

        let Some(head) = self.heads.get(owner).cloned() else {
            return self.not_called(written.args);
        };
        let head = head.makes.as_deref().cloned().unwrap_or(head);
        let choice = match written.brackets {
            Some(at) => self.written_choice(short(owner), &head, at),
            None => Choice::new(&head, written.wanted),
        };
        self.call_of(owner, &head, choice, written.args, written.call)
    }

    /// `Class.method(...)`, `Class[T].method(...)`, `Enum.method(...)`, or `cls.method(...)`.
    pub fn call_on_owner(
        &mut self,
        owner: &str,
        class_brackets: Option<&tree::Expr>,
        name: &tree::Name,
        written: Written,
    ) -> (ExprKind, Type) {
        let key = (owner.to_owned(), name.text.clone());

        let Some(head) = self.methods.get(&key).cloned() else {
            if let Some(call) = self.rust_associated(owner, &name.text, written) {
                return call;
            }
            if self.enums.contains_key(owner) {
                return self.variant(owner, name, Some(written.args), written.call);
            }
            return self.no_class_method(owner, name, written.args);
        };

        if head.method_kind == MethodKind::Property {
            let why = format!("`{}` is a property of an object, not the class", name.text);
            self.wrong_type(name.span, why, "read it on an object", format!("one.{}", name.text));
            return self.not_called(written.args);
        }
        if head.method_kind == MethodKind::Instance {
            let short_name = short(owner);
            let message = format!("`{}` belongs to each `{short_name}`, not the class", name.text);
            let write = format!("one.{}(...)", name.text);
            self.wrong_type(name.span, message, "call it on an object", write);
            return self.not_called(written.args);
        }

        let owner_ty = self.own_type(owner);
        self.is_of_this_file(&owner_ty, name);
        self.call_associated(owner, class_brackets, Vec::new(), name, &head, written)
    }

    /// Calls a `@staticmethod` or `@classmethod` through an instance (`u.parse(...)`), refusing `any`.
    pub fn call_instance_associated(
        &mut self,
        of: Expr,
        name: &tree::Name,
        head: &Head,

        how: Written,
    ) -> (ExprKind, Type) {
        let (owner, class_types) = match &of.ty {
            Type::Class(class, types) => (class.path.clone(), types.clone()),
            Type::Enum(one) => (one.name.clone(), Vec::new()),
            _ => return self.not_called(how.args),
        };

        self.is_of_this_file(&of.ty, name);
        let span = how.call.span;
        let (mut kind, ty) = self.call_associated(&owner, None, class_types, name, head, how);

        let is_class = matches!(of.ty, Type::Class(..));
        self.kinds.asked.of_class.insert(name.text.clone());
        if !of.may_act_or_stop() {
            called_by(&mut kind, is_class.then_some(of));
            return (kind, ty);
        }
        self.once("owner", of, |_, of| {
            called_by(&mut kind, is_class.then_some(of));
            Expr { kind, ty, span }
        })
    }

    /// Reports an unknown static/class method on a class.
    fn no_class_method(
        &mut self,
        owner: &str,
        name: &tree::Name,

        args: &[tree::Arg],
    ) -> (ExprKind, Type) {
        let mut known: Vec<String> = self
            .methods
            .iter()
            .filter_map(|((of, m), h)| {
                (of == owner && !h.method_kind.on_instance()).then_some(m.clone())
            })
            .collect();

        known.sort();
        let message = format!("`{}` has no `{}`", short(owner), name.text);
        self.unknown(name.span, message, &name.text, known.iter().map(String::as_str));
        self.not_called(args)
    }

    /// Calls a `@staticmethod` or `@classmethod` on `owner`, handling class and method generics.
    fn call_associated(
        &mut self,
        owner: &str,
        class_brackets: Option<&tree::Expr>,
        known_class_types: Vec<Type>,
        name: &tree::Name,

        head: &Head,
        how: Written,
    ) -> (ExprKind, Type) {
        let call = how.call;
        let class_open = self.open_classes.get(owner).cloned().unwrap_or_default();
        let class_count = class_open.len();
        let has_explicit = !known_class_types.is_empty();

        let mut combined = head.clone();
        if !has_explicit && class_count > 0 {
            let mut all = class_open.clone();
            all.extend(head.generics.iter().cloned());
            combined.generics = all;
        }

        let choice =
            self.associated_choice(owner, &class_open, class_brackets, name, &combined, &how);
        let key = (Some(owner.to_owned()), name.text.clone());
        let lent = self.lent_by(&combined).map(Box::new);
        let Given { args, waiting, head, types, .. } =
            self.arguments(&key, &combined, choice, how.args, call.span);

        let (class_types, method_types) = if has_explicit {
            (known_class_types, types)
        } else if class_count > 0 && types.len() >= class_count {
            let mut rest = types;
            let tail = rest.split_off(class_count);
            (rest, tail)
        } else {
            (Vec::new(), types)
        };

        if has_explicit {
            self.copies_receiver(&key, &class_types, name.span);
        }

        let kind = ExprKind::CallStatic(Box::new(StaticCall {
            is_async: head.is_async,
            class: owner.to_owned(),
            name: name.text.clone(),
            class_types,

            types: method_types,
            args,
            lent,
            gives_own: head.gives_own.clone(),
            by: None,
        }));
        self.called(kind, &head, waiting, call)
    }

    /// Resolves written or inferred generic type arguments for a static/class method call.
    fn associated_choice(
        &mut self,
        owner: &str,
        class_open: &[crate::types::TypeParam],
        class_brackets: Option<&tree::Expr>,
        name: &tree::Name,

        combined: &Head,
        how: &Written,
    ) -> Choice {
        if let Some(at) = class_brackets {
            let class_head = Head { generics: class_open.to_vec(), ..Head::default() };
            let chosen = self.written_choice(short(owner), &class_head, at);
            let mut choice = Choice::new(combined, how.wanted);

            for (k, v) in chosen.chosen {
                choice.chosen.insert(k, v);
            }
            choice.is_written = true;
            return choice;
        }

        match how.brackets {
            Some(at) => self.written_choice(&name.text, combined, at),
            None => Choice::new(combined, how.wanted),
        }
    }

    /// Reports an omitted Python static method called on a built-in type name (`str.maketrans`, etc.).
    pub(super) fn builtin_replaced(
        &mut self,
        of: &tree::Expr,
        name: &tree::Name,
        args: &[tree::Arg],
    ) -> Option<(ExprKind, Type)> {
        let tree::ExprKind::Name(word) = &of.kind else { return None };
        if self.meaning(word).is_some() {
            return None;
        }
        let ty = match word.as_str() {
            "str" => Type::Str,
            "bytes" => Type::Bytes,
            "int" => Type::Int,
            _ => return None,
        };

        let (label, write) = replaced_method(&ty, &name.text)?;
        self.wrong_type(name.span, format!("{ty} has no `{}`", name.text), label, write.to_owned());
        Some(self.not_called(args))
    }
}

/// Notes the object of a call, also below what handles its error.
fn called_by(kind: &mut ExprKind, of: Option<Expr>) {
    match kind {
        ExprKind::CallStatic(call) => call.by = of.map(Box::new),
        ExprKind::Handled { call, .. } => called_by(&mut call.kind, of),
        _ => {}
    }
}
