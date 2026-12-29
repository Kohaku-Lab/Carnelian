//! Calls of functions and methods of crates.

use crate::check::checker::{Checker, Head};
use crate::check::crates::Taken;
use crate::check::declarations::Choice;
use crate::check::values::Given;
use crate::diagnostics::{Diagnostic, Kind};
use crate::imports::{Shape, Signature};
use crate::program::{Expr, ExprKind, Mode, Param, RustCall};
use crate::syntax::tree;
use crate::types::Type;

/// The function that makes a value of a type, as nearly every crate calls it.
const NEW: &str = "new";

/// A function of a crate at the place where it is called.
struct Called<'a> {
    /// The path of a function, or the name of a method.
    path: String,
    /// How a message names it.
    name: &'a str,
    /// What a method is called on.
    of: Option<Expr>,
    args: &'a [tree::Arg],
    call: &'a tree::Expr,
}

impl Checker {
    /// `name(args)`, where `name` means something from a crate.
    pub fn call_taken(
        &mut self,
        name: &str,
        taken: &Taken,
        args: &[tree::Arg],
        call: &tree::Expr,
    ) -> (ExprKind, Type) {
        let path = match taken {
            Taken::Function(path, signature) => {
                let called = Called { path: path.clone(), name, of: None, args, call };
                return self.call_rust(called, signature);
            }
            Taken::Derive(_) => {
                let message = format!("`{name}` is only there for `@derive({name})`");
                self.wrong(Kind::Type, call.span, message);
                return self.not_called(args);
            }
            Taken::Type(path) => path,
        };

        let functions = self.type_at(path).map(|one| &one.functions);
        let Some(signature) = functions.and_then(|all| all.get(NEW)).cloned() else {
            let message = format!("a `{name}` is not made like this; the crate gives one");
            self.wrong(Kind::Type, call.span, message);
            return self.not_called(args);
        };
        let path = format!("{path}::{NEW}");
        self.call_rust(Called { path, name, of: None, args, call }, &signature)
    }

    /// `of.name(args)`, where `of` is the type of a crate with this path.
    pub fn call_of_type(
        &mut self,
        path: &str,
        name: &tree::Name,
        args: &[tree::Arg],
        call: &tree::Expr,
    ) -> (ExprKind, Type) {
        let Some(signature) = self.signature(path, name) else {
            return self.not_called(args);
        };

        if signature.as_ref().is_ok_and(|one| one.is_method) {
            let message = format!("`{}` is called on a value, and this is a type", name.text);
            let write = format!("x.{}(...)", name.text);
            self.wrong_type(name.span, message, "how it is written", write);
            return self.not_called(args);
        }
        let path = format!("{path}::{}", name.text);
        self.call_rust(Called { path, name: &name.text, of: None, args, call }, &signature)
    }

    /// `of.name(args)`, where `of` is a value of a crate.
    pub fn call_on_rust(
        &mut self,
        of: Expr,
        name: &tree::Name,
        args: &[tree::Arg],
        call: &tree::Expr,
    ) -> (ExprKind, Type) {
        let Type::Rust(ty) = &of.ty else {
            return self.not_called(args);
        };
        let Some(signature) = self.signature(&ty.path, name) else {
            return self.not_called(args);
        };

        if signature.as_ref().is_ok_and(|one| !one.is_method) {
            let message = format!("`{}` is called on the type, and this is a value", name.text);
            let write = format!("{}.{}(...)", ty.name(), name.text);
            self.wrong_type(name.span, message, "how it is written", write);
            return self.not_called(args);
        }
        let (path, of) = (name.text.clone(), Some(of));
        self.call_rust(Called { path, name: &name.text, of, args, call }, &signature)
    }

    /// The function `name` of a type. When it has none, that is said.
    fn signature(&mut self, path: &str, name: &tree::Name) -> Option<Result<Signature, String>> {
        let one = self.type_at(path)?;
        if let Some(signature) = one.functions.get(&name.text) {
            return Some(signature.clone());
        }

        let known: Vec<String> = one.functions.keys().cloned().collect();
        let of = path.rsplit("::").next().unwrap_or(path);
        let message = format!("{of} has no `{}`", name.text);
        self.unknown(name.span, message, &name.text, known.iter().map(String::as_str));
        None
    }

    /// A call of a function that is `signature`, or nothing that the language can call.
    fn call_rust(
        &mut self,
        called: Called,
        signature: &Result<Signature, String>,
    ) -> (ExprKind, Type) {
        let made = signature.clone().and_then(|one| self.head_of(&one).map(|head| (one, head)));
        let (signature, head) = match made {
            Ok(made) => made,
            Err(why) => {
                let message = format!("`{}` cannot be called from here: {why}", called.name);
                let wrong = Diagnostic::new(Kind::Type, called.call.span, message);
                self.found.push(wrong.or("call it in a function that is written in Rust", "rust:"));
                return self.not_called(called.args);
            }
        };

        // The arguments, and what the result looks into.
        let key = (None, called.name.to_owned());
        let choice = Choice::default();
        let Given { args, waiting, .. } =
            self.arguments(&key, &head, choice, called.args, called.call.span);
        let looks_into = match head.gives.foreign().is_some_and(|one| one.borrows) {
            true => self.looked_into(&signature, called.of.as_ref(), &args),
            false => Vec::new(),
        };

        let kind = ExprKind::Rust(Box::new(RustCall {
            name: called.path,
            of: called.of,
            args,
            takes: signature.params.into_iter().map(|(_, shape)| shape).collect(),
            gives: signature.gives,
            looks_into,
        }));
        self.called(kind, &head, waiting, called.call)
    }

    /// What a function takes and gives in the types of the language, or why it has none for that.
    fn head_of(&self, signature: &Signature) -> Result<Head, String> {
        let known = |shape: &Shape| {
            let what = || "it has to do with a type that is no struct and no enum".to_owned();
            self.type_of_shape(shape).ok_or_else(what)
        };

        // Rust keeps what it does not only look at.
        let params = signature.params.iter().map(|(name, shape)| {
            let ty = known(shape)?;
            let mode = if shape.is_kept() { Mode::Take } else { Mode::Read };
            Ok(Param { mode, name: name.clone(), ty, is_open: false, default: None, span: None })
        });
        let params = params.collect::<Result<Vec<Param>, String>>()?;

        let mut raises = Vec::new();
        if let Some(path) = &signature.raises {
            let error = self.type_at(path);
            if !error.is_some_and(|one| one.is_error) {
                return Err(format!("it fails with a `{path}`, which is no error of Rust"));
            }
            if error.is_some_and(|one| one.borrows) {
                return Err(format!("it fails with a `{path}`, which looks into something else"));
            }
            raises.push(self.name_of(path));
        }

        Ok(Head {
            written: params.iter().map(|one| format!("{}: {}", one.name, one.ty)).collect(),
            params,
            gives: known(&signature.gives)?,
            raises,
            ..Head::default()
        })
    }
}
