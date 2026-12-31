//! Named functions, built-ins, and unbound methods used as 1-argument callables.

use crate::check::checker::Checker;
use crate::contracts::changes;
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind, MethodKind};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::builtins::{Function, Method};
use crate::types::{short, Size, Type};

impl Checker {
    /// Whether `value` is a built-in, unbound method, or open function that needs its input type.
    pub fn is_unbound_callable(&self, value: &tree::Expr) -> bool {
        self.is_direct_callable(value, false)
    }

    /// Whether `value` should be applied directly as a named function, built-in, or unbound method.
    pub fn is_direct_callable(&self, value: &tree::Expr, for_key: bool) -> bool {
        match &value.kind {
            tree::ExprKind::Name(word) if self.is_free_name(word) => {
                if let Some(head) = self.heads.get(&self.full(word)) {
                    return for_key
                        || head.is_class
                        || !head.generics.is_empty()
                        || head.params.iter().any(|param| param.default.is_some());
                }

                Function::named(word).is_some()
                    || Size::named(word).is_some()
                    || self.taken.contains_key(word)
                    || matches!(self.near_types.get(word), Some(Type::Distinct(..)))
            }
            tree::ExprKind::Attribute { of, name } => self.is_type_method(of, name),
            _ => false,
        }
    }

    /// Turns a built-in, unbound method, or open function into a 1-arg closure for `wanted`.
    pub fn callable_as_closure(
        &mut self,
        value: &tree::Expr,
        wanted: &Type,
    ) -> Option<(ExprKind, Type)> {
        let Type::Function(sig) = wanted else { return None };
        let [taken] = sig.takes.as_slice() else { return None };
        let is_open = taken.ty.has(&|ty| {
            *ty == Type::Broken
                || matches!(ty, Type::Param(one) if !self.open.contains_key(&one.name))
        });
        if !sig.raises.is_empty() || is_open || !self.is_direct_callable(value, false) {
            return None;
        }

        let span = value.span;
        let arg = tree::Name { text: "arg1".to_owned(), span };
        let params = [(arg.clone(), taken.clone())];
        Some(self.closure(&params, &[], span, |checker| {
            let body = checker
                .apply_direct_callable(value, &arg, &taken.ty, false)
                .unwrap_or_else(|| checker.broken_at(span));
            let gives = body.ty.clone();
            (Vec::new(), Some(body), gives)
        }))
    }

    /// Applies a bare function, built-in, or unbound method to the already-bound `arg`.
    pub fn apply_direct_callable(
        &mut self,
        callee: &tree::Expr,
        arg: &tree::Name,
        item: &Type,
        for_key: bool,
    ) -> Option<Expr> {
        match &callee.kind {
            tree::ExprKind::Attribute { of, name } => {
                self.apply_type_method(of, name, arg, item, callee.span, for_key)
            }
            tree::ExprKind::Name(word) if self.is_free_name(word) => {
                self.apply_named_callable(word, arg, callee.span, for_key)
            }
            _ => None,
        }
    }

    /// Applies a bare function, constructor, built-in, or crate callable to `arg`.
    fn apply_named_callable(
        &mut self,
        word: &str,
        arg: &tree::Name,
        span: Span,
        for_key: bool,
    ) -> Option<Expr> {
        if let Some(head) = self.heads.get(&self.full(word)).cloned() {
            let check = head.makes.as_deref().unwrap_or(&head);
            if self.refused_head(word, check, span, false, for_key) {
                return Some(self.broken_at(span));
            }
            let synth = call_with_arg(tree::ExprKind::Name(word.to_owned()), arg, span);
            return Some(self.eval_direct_call(&synth, word, span, false, for_key));
        }

        let synth = call_with_arg(tree::ExprKind::Name(word.to_owned()), arg, span);
        Some(self.eval_direct_call(&synth, word, span, false, for_key))
    }

    /// Applies an unbound method `Type.method` (built-in, class, enum, or crate type) to `arg`.
    fn apply_type_method(
        &mut self,
        of: &tree::Expr,
        name: &tree::Name,
        arg: &tree::Name,
        item: &Type,
        span: Span,
        for_key: bool,
    ) -> Option<Expr> {
        if let Some((word, owner_ty)) = self.builtin_owner(of, item) {
            let label = format!("{word}.{}", name.text);
            if Method::named(&owner_ty, &name.text).is_some_and(|one| changes(one, &owner_ty)) {
                self.refuse_mutating(&label, span, for_key);
                return Some(self.broken_at(span));
            }
            if *item != Type::Broken && !owner_ty.takes(item) {
                let what = if for_key { "the items are" } else { "this is" };
                let message = format!("`{label}` takes {owner_ty}, and {what} {item}");
                self.wrong(Kind::Type, span, message);
                return Some(self.broken_at(span));
            }

            let synth = method_on_arg(arg, name, span);
            return Some(self.eval_direct_call(&synth, &label, span, true, for_key));
        }

        if let Some(owner) = self.owner_named(of) {
            return self.apply_owner_method(&owner, of, name, arg, item, span, for_key);
        }

        let tree::ExprKind::Name(word) = &of.kind else { return None };
        let label = format!("{word}.{}", name.text);
        let is_method = matches!(item, Type::Rust(ty) if self.has_rust_method(ty, &name.text));
        let synth = match is_method {
            true => method_on_arg(arg, name, span),
            false => call_on_attr(of, name, arg, span),
        };
        Some(self.eval_direct_call(&synth, &label, span, is_method, for_key))
    }

    /// Applies an unbound class or enum method (or 1-field variant) to `arg`.
    #[allow(clippy::too_many_arguments)]
    fn apply_owner_method(
        &mut self,
        owner: &str,
        of: &tree::Expr,
        name: &tree::Name,
        arg: &tree::Name,
        item: &Type,
        span: Span,
        for_key: bool,
    ) -> Option<Expr> {
        let label = format!("{}.{}", short(owner), name.text);
        let head = self
            .matches_owner(item, owner)
            .then(|| self.method_of(item, &name.text))
            .flatten()
            .or_else(|| self.method_of(&self.own_type(owner), &name.text));

        let Some(head) = head else {
            let synth = call_on_attr(of, name, arg, span);
            return Some(self.eval_direct_call(&synth, &label, span, false, for_key));
        };

        let is_instance = head.method_kind == MethodKind::Instance;
        if self.refused_head(&label, &head, span, is_instance, for_key) {
            return Some(self.broken_at(span));
        }
        if is_instance && *item != Type::Broken && !self.matches_owner(item, owner) {
            let what = if for_key { "the items are" } else { "this is" };
            let message = format!("`{label}` takes {}, and {what} {item}", short(owner));
            self.wrong(Kind::Type, span, message);
            return Some(self.broken_at(span));
        }

        let synth = match is_instance {
            true => method_on_arg(arg, name, span),
            false => call_on_attr(of, name, arg, span),
        };
        Some(self.eval_direct_call(&synth, &label, span, is_instance, for_key))
    }

    /// Whether `word` is not shadowed by a local binding or file constant.
    fn is_free_name(&self, word: &str) -> bool {
        self.meaning(word).is_none()
            && !self.names.contains_key(word)
            && !self.consts.contains_key(&self.full(word))
    }

    /// The built-in type named by `of`, if it is a free built-in type name.
    fn builtin_owner<'a>(&self, of: &'a tree::Expr, item: &Type) -> Option<(&'a str, Type)> {
        let tree::ExprKind::Name(word) = &of.kind else { return None };
        let free = self.is_free_name(word)
            && !self.heads.contains_key(&self.full(word))
            && !self.enums.contains_key(&self.full(word));
        free.then(|| builtin_type(word, item).map(|ty| (word.as_str(), ty))).flatten()
    }

    /// The class or enum named by `of` (including `Box[int]`).
    fn owner_named(&self, of: &tree::Expr) -> Option<String> {
        let base = match &of.kind {
            tree::ExprKind::Index { of, .. } => of.as_ref(),
            _ => of,
        };
        self.enum_named(of).or_else(|| self.class_named(base))
    }

    /// Whether `of.name` refers to a built-in type, class, enum, or crate type method/variant.
    fn is_type_method(&self, of: &tree::Expr, name: &tree::Name) -> bool {
        if self.builtin_owner(of, &Type::Broken).is_some() {
            return true;
        }

        if let Some(owner) = self.owner_named(of) {
            if self.class_consts.contains_key(&(owner.clone(), name.text.clone())) {
                return false;
            }
            let has_method = self.method_of(&self.own_type(&owner), &name.text).is_some();
            let has_variant = self.variants.get(&owner).is_some_and(|variants| {
                variants.iter().any(|(v, head)| v == &name.text && head.params.len() == 1)
            });
            return has_method || has_variant;
        }

        matches!(&of.kind, tree::ExprKind::Name(word) if self.meaning(word).is_none()
        && self.taken_type(word).is_some_and(|path| {
            self.type_at(path).is_none_or(|one| !one.constants.contains_key(&name.text))
        }))
    }

    /// Whether `item` is an instance of `owner` (or a subclass / `any` of `owner`).
    fn matches_owner(&self, item: &Type, owner: &str) -> bool {
        match item {
            Type::Class(class, _) => class.path == owner || self.is_kind_of(class, owner),
            Type::Any(class, _) => class == owner || self.is_kind_of(class, owner),
            Type::Enum(one) => one.name == owner,
            _ => false,
        }
    }
}

/// Maps a built-in type spelling to its `Type`, specializing generic containers to `item`.
fn builtin_type(word: &str, item: &Type) -> Option<Type> {
    if let Some(size) = Size::named(word) {
        return Some(Type::Sized(size));
    }
    match word {
        "str" => Some(Type::Str),
        "bytes" => Some(Type::Bytes),
        "int" => Some(Type::Int),
        "float" => Some(Type::Float),
        "bool" => Some(Type::Bool),
        "bigint" => Some(Type::BigInt),

        "list" => Some(match item {
            Type::List(_) => item.clone(),
            _ => Type::List(Box::new(Type::Broken)),
        }),
        "dict" => Some(match item {
            Type::Dict(..) => item.clone(),
            _ => Type::Dict(Box::new(Type::Broken), Box::new(Type::Broken)),
        }),

        "set" => Some(match item {
            Type::Set(_) => item.clone(),
            _ => Type::Set(Box::new(Type::Broken)),
        }),
        _ => None,
    }
}

/// Builds a synthetic `of.name(arg)` expression at `span`.
fn call_on_attr(of: &tree::Expr, name: &tree::Name, arg: &tree::Name, span: Span) -> tree::Expr {
    let callee = tree::ExprKind::Attribute { of: Box::new(of.clone()), name: name.clone() };
    call_with_arg(callee, arg, span)
}

/// Builds a synthetic `callee(arg)` expression at `span`.
fn call_with_arg(callee: tree::ExprKind, arg: &tree::Name, span: Span) -> tree::Expr {
    let one = tree::Expr { kind: tree::ExprKind::Name(arg.text.clone()), span };
    let args = vec![tree::Arg { name: None, value: one }];
    tree::Expr {
        kind: tree::ExprKind::Call { callee: Box::new(tree::Expr { kind: callee, span }), args },
        span,
    }
}

/// Builds a synthetic `arg.method()` expression at `span`.
fn method_on_arg(arg: &tree::Name, method: &tree::Name, span: Span) -> tree::Expr {
    let of = Box::new(tree::Expr { kind: tree::ExprKind::Name(arg.text.clone()), span });
    let callee = tree::Expr { kind: tree::ExprKind::Attribute { of, name: method.clone() }, span };
    tree::Expr { kind: tree::ExprKind::Call { callee: Box::new(callee), args: Vec::new() }, span }
}
