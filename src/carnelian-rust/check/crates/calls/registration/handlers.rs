//! Named async functions registered as request handlers.

use crate::check::checker::{Checker, Head};
use crate::check::crates::calls::{Called, Written};
use crate::check::crates::traits::{fits, with_types};
use crate::diagnostics::Kind;
use crate::imports::{Callable, Shape, Signature};
use crate::program::{ExprKind, Mode, RustCall, RustName};
use crate::syntax::tree;
use crate::types::{Chosen, Type};

/// The extractors which the language can check against a concrete router state.
const STATE: &str = "axum::extract::State";
/// The extractor that consumes the request body.
const JSON: &str = "axum::Json";

impl Checker {
    /// A handler parameter keeps the function item, not a reusable synchronous callback.
    pub(in crate::check::crates::calls) fn handler_call(
        &mut self,
        called: &Called,
        sig: &Callable,
        written: Written,
    ) -> Option<(ExprKind, Type)> {
        let signature = sig.as_ref().ok()?;
        let [(_, Shape::Handler(_, state))] = signature.params.as_slice() else { return None };
        let RustName::Path(path) = &called.path else { return None };
        if !path.starts_with("axum::routing::") {
            return None;
        }
        Some(self.route(path, signature, state, written).unwrap_or_else(|message| {
            self.wrong(Kind::Type, written.call.span, message);
            self.broken()
        }))
    }

    /// One handler with a state type chosen by the enclosing route or the state extractor.
    fn route(
        &mut self,
        path: &str,
        sig: &Signature,
        state: &Shape,
        written: Written,
    ) -> Result<(ExprKind, Type), String> {
        let [arg] = written.args else { return Err("give this route one async function".into()) };
        let tree::ExprKind::Name(name) = &arg.value.kind else {
            return Err("give the name of an async function here".into());
        };
        if arg.name.is_some() || written.brackets.is_some() || self.names.contains_key(name) {
            return Err("pass a named async function directly, as in `get(issued)`".into());
        }

        let function = self.full(name);
        let Some(head) = self.heads.get(&function).cloned() else {
            return Err(format!("there is no handler `{name}`"));
        };
        self.is_there_for(&function, &head, arg.value.span);
        let mut chosen = Chosen::new();
        if let Some(wanted) = written.wanted {
            fits(&sig.gives, wanted, &mut chosen);
        }

        self.handler_types(&head, state, &mut chosen)?;
        let Shape::Open(key) = state else {
            return Err("this handler needs a named state type".into());
        };
        let state = chosen.entry(key.clone()).or_insert(Type::None);
        for bound in ["std::clone::Clone", "std::marker::Send", "std::marker::Sync", "'static"] {
            if !self.has_rust_trait(state, bound) {
                return Err(format!("the route state `{state}` needs `{bound}`"));
            }
        }

        let ty = self
            .type_of_shape(&sig.gives, &chosen)
            .ok_or("the route has no concrete result type")?;
        let name = RustName::Handler(path.into(), function);
        let call = registration(name, with_types(&sig.gives, &chosen), sig.must_use.clone());
        Ok((ExprKind::Rust(Box::new(call)), ty))
    }

    /// Checks request parts before the last extractor and a concrete response afterwards.
    fn handler_types(&self, head: &Head, state: &Shape, chosen: &mut Chosen) -> Result<(), String> {
        if !head.is_async
            || !head.generics.is_empty()
            || !head.raises.is_empty()
            || head.params.len() > 16
        {
            return Err(
                "a route needs an async function with concrete inputs that handles its errors"
                    .into(),
            );
        }

        for (i, param) in head.params.iter().enumerate() {
            let ty = &param.ty;
            if param.mode != Mode::Read || !self.has_rust_trait(ty, "'static") {
                return Err(format!("a request cannot lend `{}` to a handler", param.name));
            }
            let Some(one) = ty.foreign() else {
                return Err(format!("`{ty}` is not a request extractor"));
            };
            let [inner] = one.args.as_slice() else {
                return Err(format!("unsupported request extractor `{ty}`"));
            };

            match one.path.as_str() {
                STATE if !fits(state, inner, chosen) => {
                    return Err(format!("`{ty}` does not match the state of this route"))
                }
                STATE => {}
                JSON if i + 1 != head.params.len() => {
                    return Err("`Json` reads the body; put it last in the handler".into())
                }

                JSON if !self.has_rust_trait(inner, "serde_core::de::DeserializeOwned") => {
                    return Err(format!("the request body `{inner}` needs `Deserialize`"))
                }
                JSON => {}
                _ => return Err(format!("cannot verify that `{ty}` is a request extractor")),
            }
        }

        let ty = &head.gives;
        if !matches!(ty, Type::None | Type::Str)
            && !self.has_rust_trait(ty, "axum::response::IntoResponse")
        {
            return Err(format!(
                "`{ty}` does not make an HTTP response; return `Json` of a serializable value"
            ));
        }
        Ok(())
    }
}

/// The registration expression with its function item resolved by the checker.
fn registration(name: RustName, gives: Shape, must_use: Option<String>) -> RustCall {
    RustCall {
        name,
        gives,
        must_use,
        is_async: false,
        receiver: None,
        of: None,
        raises: false,

        args: vec![],
        takes: vec![],
        types: vec![],
        borrows: vec![],
        looks_into: vec![],
        temporary: None,
    }
}
