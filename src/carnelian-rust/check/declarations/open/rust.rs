//! Implementations of Rust traits by classes and enums of this module.

use crate::check::checker::{Checker, Head};
use crate::check::near::stored_type;
use crate::check::views::View;
use crate::diagnostics::{Diagnostic, Kind};
use crate::imports::{Receiver, Shape, Signature};
use crate::program::Mode;
use crate::syntax::tree::{Function, Name, TypeName};
use crate::types::Type;

impl Checker {
    /// The contract a method belongs to, in Carnelian or Rust.
    pub fn contract_of(&self, of: &str, method: &str) -> Option<String> {
        let mut kept = self.kept.get(of)?.iter();
        let key = (of.to_owned(), method.to_owned());
        if let Some(path) = self.methods.get(&key)?.rust_contract.as_ref() {
            return Some(path.clone());
        }
        kept.find(|name| self.methods.contains_key(&((*name).clone(), method.to_owned()))).cloned()
    }

    /// Checks an imported contract and records its full name for Rust and other files.
    pub fn rust_implementation(
        &mut self,
        of: &Name,
        base: &TypeName,
        methods: &[Function],
    ) -> bool {
        let name = &base.name.text;
        let Some(path) = self.taken_trait(name).map(str::to_owned) else { return false };
        let span = base.name.span;
        if of.text.starts_with("::") {
            self.wrong(Kind::Type, span, "implement a Rust trait on your own class or enum");
            return true;
        }

        let contract = self.rust_trait(&path).unwrap().clone();
        let tag = format!("::{path}");
        if let Some(why) = contract.blocked {
            self.wrong(Kind::Type, span, format!("cannot implement `{name}`: {why}"));
            return true;
        }
        if !self.kept.entry(of.text.clone()).or_default().insert(tag.clone()) {
            self.wrong(Kind::Type, span, format!("`{}` already implements `{name}`", of.text));
            return true;
        }

        let mut missing = contract.required;
        for method in methods {
            let given = &method.name;
            match &method.contract {
                Some(own) if self.taken_trait(&own.name.text) != Some(&path) => continue,
                None if !contract.functions.contains_key(&given.text) => continue,
                _ => {}
            }

            let Some(signature) = contract.functions.get(&given.text) else {
                let message = format!("`{name}` has no method `{}`", given.text);
                self.wrong_type(
                    given.span,
                    message,
                    "add it separately",
                    format!("implement {}:", of.text),
                );
                continue;
            };

            missing.retain(|m| *m != given.text);
            self.rust_method(of, given, &tag, signature, true);
        }
        for method in missing {
            let signature = &contract.functions[&method];
            self.rust_method(of, &Name { text: method, span }, &tag, signature, false);
        }
        true
    }

    /// Checks the exact receiver, parameter types, return type and error of a Rust method.
    fn rust_method(
        &mut self,
        of: &Name,
        method: &Name,
        path: &str,
        call: &crate::imports::Callable,
        supplied: bool,
    ) {
        let name = &method.text;
        let trait_name = crate::types::short(path);
        let expected = call.as_ref().ok().and_then(|sig| self.rust_header(sig));

        let Some(expected) = expected else {
            let why = match (path, name.as_str()) {
                ("::std::io::Read", "read") => {
                    "it needs a writable byte slice, but bytes are immutable"
                }
                _ => call
                    .as_ref()
                    .err()
                    .map_or("its signature cannot be written here", String::as_str),
            };

            self.wrong(
                Kind::Type,
                method.span,
                format!("cannot implement `{trait_name}.{name}`: {why}"),
            );
            return;
        };

        if !supplied {
            let message = format!("`{}` needs `{name}` for `{trait_name}`", of.text);
            let wrong = Diagnostic::new(Kind::Type, method.span, message);
            self.found.push(wrong.or("add this method", expected.written(name)));
            return;
        }

        let key = (of.text.clone(), name.clone());
        let own = self.methods.get_mut(&key).unwrap();
        own.rust_contract = Some(path.to_owned());
        if !expected.matches(own) {
            let message = format!("`{name}` does not match `{trait_name}`");
            self.wrong_type(method.span, message, "use this signature", expected.written(name));
        }
    }

    /// The exact types in an implementation, without the conversions allowed at a call site.
    fn rust_header(&self, sig: &Signature) -> Option<Header> {
        let receiver = match sig.receiver? {
            Receiver::Looks => Mode::Read,
            Receiver::Changes => Mode::Mutable,
            Receiver::UsesUp => return None,
        };
        if sig.is_async || !sig.generics.is_empty() || !sig.open.is_empty() {
            return None;
        }

        let params = sig.params.iter().map(|(name, shape)| {
            let (mode, ty) = match shape {
                Shape::Bytes => (Mode::Read, Type::Bytes),
                Shape::Text => (Mode::Read, Type::Str),
                Shape::Items(item) => {
                    (Mode::Read, Type::List(Box::new(stored_type(item, &Default::default())?)))
                }

                other => {
                    let ty = stored_type(other, &Default::default())?;
                    let mode = if ty.is_plain() { Mode::Read } else { Mode::Take };
                    (mode, ty)
                }
            };
            Some((name.clone(), mode, ty))
        });

        let gives = match &sig.gives {
            Shape::Nothing => Type::None,
            other => stored_type(other, &Default::default())?,
        };
        let raises = sig.raises.iter().map(|path| self.name_of(path)).collect();
        Some(Header { receiver, params: params.collect::<Option<_>>()?, gives, raises })
    }
}

/// The declaration that produces the Rust method a trait asks for.
struct Header {
    receiver: Mode,
    params: Vec<(String, Mode, Type)>,
    gives: Type,
    raises: Vec<String>,
}

impl Header {
    /// Whether this method gives Rust the required signature.
    fn matches(&self, own: &Head) -> bool {
        let same = own.params.iter().zip(&self.params).all(|(p, (_, mode, ty))| {
            p.mode == *mode && p.ty == *ty && p.passing == Default::default()
        });
        same && !own.is_async
            && own.params.len() == self.params.len()
            && own.receiver == Some(self.receiver)
            && own.generics.is_empty()
            && own.gives == self.gives
            && own.view == View::None
            && own.gives_own.is_none()
            && own.raises == self.raises
    }

    /// The declaration a user can fill in.
    fn written(&self, name: &str) -> String {
        let receiver = if self.receiver == Mode::Mutable { "mutable self" } else { "self" };
        let mut params = vec![receiver.to_owned()];
        for (param, mode, ty) in &self.params {
            let held = if *mode == Mode::Take { "own " } else { "" };
            params.push(format!("{param}: {held}{ty}"));
        }

        let mut head = format!("def {name}({})", params.join(", "));
        if self.gives != Type::None {
            head.push_str(&format!(" -> {}", self.gives));
        }
        if !self.raises.is_empty() {
            head.push_str(&format!(" raise {}", self.raises.join(", ")));
        }
        format!("{head}:")
    }
}
