//! What is called.

use crate::check::checker::Checker;
use crate::check::crates::Written;
use crate::check::declarations::{Choice, NEW};
use crate::check::near::BUILTIN;
use crate::check::values::calls::forms::replaced_method;
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind};
use crate::source::Span;
use crate::syntax::{tree, write_value};
use crate::types::builtins::Function;
use crate::types::{Size, Type};

impl Checker {
    /// A call. `wanted` tells an empty set what it holds.
    pub fn call(&mut self, call: &tree::Expr, wanted: Option<&Type>) -> (ExprKind, Type) {
        let tree::ExprKind::Call { callee, args } = &call.kind else {
            return self.broken();
        };

        let (callee, brackets) = self.without_brackets(callee);

        let written = Written { args, brackets, wanted, call };
        let name = match &callee.kind {
            tree::ExprKind::Name(name) if name.starts_with(NEW) => {
                return self.new_object(args, call, &name[NEW.len()..]);
            }
            tree::ExprKind::Name(name) if name.starts_with("with.") => {
                return self.of_a_with(name, written);
            }

            tree::ExprKind::Name(name) => name,
            tree::ExprKind::Attribute { of, name } => {
                return self
                    .associated_part(of, name, written)
                    .unwrap_or_else(|| self.method(of, name, written));
            }

            _ => {
                let value = self.value(callee);
                if matches!(value.ty.bare(), Type::Function(_)) {
                    let name = write_value(callee);
                    return self.call_value(value, &name, args, call);
                }
                if value.ty != Type::Broken {
                    self.wrong(Kind::Type, callee.span, "only a function can be called");
                }
                return self.not_called(args);
            }
        };

        if let Some(builtin) = name.strip_prefix(BUILTIN) {
            return self.call_of_language(builtin, callee, args, wanted, call);
        }
        self.call_named(name, callee, written)
    }

    /// Resolves a call whose callee is a plain name.
    fn call_named(
        &mut self,
        name: &str,
        callee: &tree::Expr,
        written: Written,
    ) -> (ExprKind, Type) {
        let Written { args, brackets, wanted, call } = written;
        if name == "cls" {
            if let Some(owner) = self.cls_owner.clone() {
                return self.call_cls(&owner, callee.span, written);
            }
        }
        if self.meaning(name).is_some() {
            return self.call_of_value(name, callee, args, call);
        }

        let (full, input) = self.sequence_call(self.full(name), args);
        if matches!(full.as_str(), "__crn_std::math::inf" | "__crn_std::math::nan") {
            let why = format!("`{name}` is a constant, not a function");
            self.wrong_type(call.span, why, "use its value", name.to_owned());
            return self.not_called(args);
        }

        if let Some(head) = self.heads.get(&full).cloned() {
            let head = head.makes.as_deref().cloned().unwrap_or(head);
            let mut choice = match brackets {
                Some(at) => self.written_choice(name, &head, at),
                None => Choice::new(&head, wanted),
            };
            choice.input = input;
            return self.call_of(&full, &head, choice, args, call);
        }

        let ty =
            self.near_types.get(name).cloned().or_else(|| self.renamed_type(name, callee.span));
        if let Some(Type::Distinct(of, base)) = ty {
            return self.distinct_value(of, *base, args, call, brackets.is_some());
        }

        if let Some(taken) = self.taken.get(name).cloned() {
            return self.call_taken(name, &taken, written);
        }
        self.call_of_language(name, callee, args, wanted, call)
    }

    /// A call of what the language has by itself.
    fn call_of_language(
        &mut self,
        name: &str,
        callee: &tree::Expr,
        args: &[tree::Arg],
        wanted: Option<&Type>,
        call: &tree::Expr,
    ) -> (ExprKind, Type) {
        if name == "next" {
            return self.next_item(args, call.span);
        }
        if let Some(size) = Size::named(name) {
            return self.of_size(size, args, call);
        }

        match Function::named(name) {
            Some(function) if self.wrong_keywords(function, args, call.span) => self.broken(),
            Some(Function::Set) => self.new_set(args, wanted, call),
            Some(function) => self.builtin(function, args, wanted, call),

            None if name == "tuple" => {
                let message = "a tuple needs a fixed number of items; use a list instead";
                self.wrong(Kind::Type, call.span, message);
                self.broken()
            }
            None => {
                self.no_function(name, callee.span);
                self.not_called(args)
            }
        }
    }

    /// A call of a name that is a value here.
    fn call_of_value(
        &mut self,
        name: &str,
        callee: &tree::Expr,
        args: &[tree::Arg],
        call: &tree::Expr,
    ) -> (ExprKind, Type) {
        if let Some(of) = self.recursive_call(name, callee.span) {
            return self.call_value(of, name, args, call);
        }
        let (kind, ty) = self.name(name, callee.span);
        if matches!(ty.bare(), Type::Function(_)) {
            return self.call_value(Expr { kind, ty, span: callee.span }, name, args, call);
        }
        if self.method_of(&ty, "__call__").is_some() {
            let own = tree::Name { text: "__call__".to_owned(), span: callee.span };
            let written = Written { args, brackets: None, wanted: None, call };
            return self.method(callee, &own, written);
        }

        if ty != Type::Broken {
            let message = format!("`{name}` is a value here, and only a function can be called");
            self.wrong(Kind::Type, callee.span, message);
        }
        self.not_called(args)
    }

    /// What is called, and the types behind it: `name[int](...)` and `x.name[int](...)` say what the open types
    /// are.
    fn without_brackets<'a>(
        &self,
        callee: &'a tree::Expr,
    ) -> (&'a tree::Expr, Option<&'a tree::Expr>) {
        match &callee.kind {
            tree::ExprKind::Index { of, at }
                if self.is_open_name(of) || matches!(of.kind, tree::ExprKind::Attribute { .. }) =>
            {
                (of, Some(at))
            }
            _ => (callee, None),
        }
    }

    /// Whether a name with brackets behind it says what the open types of a function or a class are.
    fn is_open_name(&self, of: &tree::Expr) -> bool {
        match &of.kind {
            tree::ExprKind::Name(name) => {
                let is_known = self.heads.contains_key(&self.full(name));
                self.meaning(name).is_none() && (is_known || self.taken.contains_key(name))
            }
            _ => false,
        }
    }

    /// A call on a type, or `None` for a method of a value.
    pub(in crate::check::values) fn associated_part(
        &mut self,
        of: &tree::Expr,
        name: &tree::Name,
        written: Written,
    ) -> Option<(ExprKind, Type)> {
        if matches!(&of.kind, tree::ExprKind::Name(word) if word == "cls") {
            if let Some(owner) = self.cls_owner.clone() {
                return Some(self.call_on_owner(&owner, None, name, written));
            }
        }

        if let tree::ExprKind::Name(word) = &of.kind {
            if name.text == "fromkeys" && self.builtin_named(word) == Some(Function::Dict) {
                return self.dict_from_keys(written);
            }
        }

        if let Some(result) = self.builtin_replaced(of, name, written.args) {
            return Some(result);
        }

        if let Some(one) = self.enum_named(of) {
            if self.methods.contains_key(&(one.clone(), name.text.clone())) {
                return Some(self.call_on_owner(&one, None, name, written));
            }
            return Some(self.variant(&one, name, Some(written.args), written.call));
        }

        // `Stack[int].empty()` or `HashMap[str, int].new()` says what the type is made for.
        let (of_type, class_brackets) = match &of.kind {
            tree::ExprKind::Index { of, at } => (&**of, Some(at)),
            _ => (of, None),
        };
        if let Some(class) = self.class_named(of_type) {
            return Some(self.call_on_owner(&class, class_brackets.map(|v| &**v), name, written));
        }

        let path = match &of_type.kind {
            tree::ExprKind::Name(of) if self.meaning(of).is_none() => self.taken_type(of),
            _ => None,
        };

        match path.map(str::to_owned) {
            Some(path) if !self.unit_receiver(&path, &name.text) => {
                Some(self.call_of_type(&path, name, written))
            }
            _ => None,
        }
    }

    /// Reports an omitted Python static method called on a built-in type name (`str.maketrans`, etc.).
    fn builtin_replaced(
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

    /// Says that there is no function with this name.
    fn no_function(&mut self, name: &str, span: Span) {
        if self.inside.iter().any(|one| one == name) {
            let message = format!("`{name}` cannot call through another local function");
            let write = format!("def _{name}(...):");
            return self.wrong_type(span, message, "put it beside this one", write);
        }

        if name == "open" {
            let message = "a file is opened by `with`, which closes it again".to_owned();
            let write = "with (open(path) or raise) as file:".to_owned();
            return self.wrong_type(span, message, "how it is written", write);
        }

        if name == "super" {
            let message = "no class above has a method with this name".to_owned();
            let write = "class Strict(Gate):".to_owned();
            return self.wrong_type(span, message, "it reaches the class in brackets", write);
        }

        let own = self.heads.keys().filter(|name| !name.contains("::"));
        let known = own.chain(self.taken.keys()).chain(self.near.keys());
        let known: Vec<String> = known.cloned().collect();
        let builtins = Function::ALL.iter().map(|(name, _)| *name);
        let names = known.iter().map(String::as_str).chain(builtins);

        self.unknown(span, format!("there is no function `{name}`"), name, names);
    }

    /// The result of a call that cannot be made. What is wrong with its arguments is still said.
    pub fn not_called(&mut self, args: &[tree::Arg]) -> (ExprKind, Type) {
        for arg in args {
            if !matches!(arg.value.kind, tree::ExprKind::Lambda(_)) {
                self.value(&arg.value);
            }
        }
        self.broken()
    }
}
