//! Named async functions registered as request handlers.

use crate::check::checker::{Checker, Head};
use crate::check::crates::calls::{Called, Written};
use crate::check::crates::traits::{fits, with_types};
use crate::check::crates::Taken;
use crate::diagnostics::Kind;
use crate::imports::{Callable, Shape, Signature};
use crate::program::{ExprKind, Mode, RustCall, RustName};
use crate::syntax::tree;
use crate::types::{Chosen, Type};

/// The extractors which the language can check against a concrete router state.
const STATE: &str = "axum::extract::State";
/// The extractor that consumes the request body.
const JSON: &str = "axum::Json";
/// The extractor for the URL query parameters.
const QUERY: &str = "axum::extract::Query";
/// The extractor for a websocket upgrade request.
const UPGRADE: &str = "axum::extract::ws::WebSocketUpgrade";

impl Checker {
    /// A chain of routes starting with a bare router shares its handlers' state type.
    pub fn router_type(&self, of: &tree::Expr, method: &str, how: Written) -> Option<Type> {
        if method != "route" {
            return None;
        }

        let mut source = of;
        let path = loop {
            let tree::ExprKind::Call { callee, args } = &source.kind else { return None };
            match &callee.kind {
                tree::ExprKind::Attribute { of, name } if name.text == "route" => source = of,
                tree::ExprKind::Name(name) if args.is_empty() && !self.names.contains_key(name) => {
                    let Taken::Type(path) = self.taken.get(name)? else { return None };
                    break path;
                }
                _ => return None,
            }
        };

        if path != "axum::Router" {
            return None;
        }
        if let Some(ty) = how.wanted.filter(|t| t.foreign().is_some_and(|f| f.path == *path)) {
            return Some(ty.clone());
        }

        let [_, route] = how.args else {
            return None;
        };
        let tree::ExprKind::Call { callee, args } = &route.value.kind else { return None };
        let tree::ExprKind::Name(method) = &callee.kind else { return None };
        let Taken::Function(handler, sig) = self.taken.get(method)? else { return None };
        if !handler.starts_with("axum::routing::") || self.names.contains_key(method) {
            return None;
        }

        let [(_, Shape::Handler(..))] = sig.as_ref().as_ref().ok()?.params.as_slice() else {
            return None;
        };

        let [arg] = args.as_slice() else { return None };
        let tree::ExprKind::Name(name) = &arg.value.kind else { return None };
        let head = self.heads.get(&self.full(name))?;
        let state = head.params.iter().filter_map(|p| p.ty.foreign()).find(|t| t.path == STATE)?;
        self.rust_type(path, state.args.clone())
    }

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
                let why = match bound {
                    "std::clone::Clone" => "cannot be copied for each request",
                    "'static" => "borrows data that may be gone before the next request",
                    _ => "cannot be shared by requests on different threads",
                };
                return Err(format!(
                    "the route state `{state}` {why}; store independent data instead"
                ));
            }
        }

        let ty = self
            .type_of_shape(&sig.gives, &chosen)
            .ok_or("the route has no concrete result type")?;
        if needs_handoff(&head) {
            self.handoffs.insert(function.clone());
        }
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

        self.extractors(head, state, chosen)?;
        self.response(&head.gives)
    }

    /// The request parts accepted at each position, including a final body reader.
    fn extractors(&self, head: &Head, state: &Shape, chosen: &mut Chosen) -> Result<(), String> {
        for (i, param) in head.params.iter().enumerate() {
            let ty = &param.ty;
            let upgrade =
                ty.foreign().is_some_and(|one| one.path == UPGRADE && one.args.is_empty());
            let state_owned = ty.foreign().is_some_and(|f| f.path == STATE && f.stored.is_empty())
                && head.params.iter().any(|p| p.ty.foreign().is_some_and(|f| f.path == UPGRADE));

            let allowed = match param.mode {
                Mode::Read => true,
                Mode::Take => upgrade || state_owned,
                Mode::Mutable => {
                    ty.foreign().is_some_and(|one| one.path == STATE) && ty.atomic_state()
                }
            };
            if !allowed || param.is_view || !self.has_rust_trait(ty, "'static") {
                return Err(format!("a request cannot lend `{}` to a handler", param.name));
            }

            let Some(one) = ty.foreign() else {
                return Err(format!("`{ty}` is not a request extractor"));
            };
            if upgrade {
                continue;
            }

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

                JSON | QUERY if !self.has_rust_trait(inner, "serde_core::de::DeserializeOwned") => {
                    let source = if one.path == QUERY { "query" } else { "request body" };
                    return Err(format!("the {source} `{inner}` needs `Deserialize`"));
                }
                JSON | QUERY => {}
                _ => return Err(format!("cannot verify that `{ty}` is a request extractor")),
            }
        }

        Ok(())
    }

    /// A registered handler owns its upgrade request and hands its response to the server.
    pub fn handler_heads(&mut self, module: &tree::Module, heads: &mut [Option<Head>]) -> bool {
        if self.handoffs.is_empty() {
            return false;
        }
        let mut changed = false;
        for (item, head) in module.items.iter().zip(heads) {
            let name = &item.name().text;
            if !self.handoffs.remove(name) {
                continue;
            }
            let Some(head) = head else { continue };

            let upgrade =
                head.params.iter().any(|p| p.ty.foreign().is_some_and(|f| f.path == UPGRADE));
            for p in &mut head.params {
                if p.ty.foreign().is_some_and(|f| {
                    f.path == UPGRADE || upgrade && f.path == STATE && f.stored.is_empty()
                }) {
                    p.mode = Mode::Take;
                }
            }

            if complete(&head.gives) {
                head.gives_own = Some(Box::new(head.gives.clone()));
            }
            self.heads.insert(name.clone(), head.clone());
            changed = true;
        }
        changed
    }

    /// The status and body returned to the server.
    fn response(&self, ty: &Type) -> Result<(), String> {
        if !complete(ty)
            && !matches!(ty, Type::None | Type::Str)
            && !self.has_rust_trait(ty, "axum::response::IntoResponse")
        {
            return Err(format!(
                "`{ty}` does not make an HTTP response; return `Json` of a serializable value"
            ));
        }
        Ok(())
    }
}

/// The concrete HTTP response that Axum supplies after an upgrade.
fn complete(ty: &Type) -> bool {
    matches!(ty,Type::Rust(response) if response.path == "axum::http::Response"
            && matches!(response.args.as_slice(),[Type::Rust(body)] if body.path=="axum::body::Body"))
}

/// Whether registration added a requirement not yet present in the signature.
fn needs_handoff(head: &Head) -> bool {
    complete(&head.gives) && head.gives_own.is_none()
        || head
            .params
            .iter()
            .any(|p| p.mode != Mode::Take && p.ty.foreign().is_some_and(|f| f.path == UPGRADE))
}

/// The registration expression with its function item resolved by the checker.
fn registration(name: RustName, gives: Shape, must_use: Option<String>) -> RustCall {
    RustCall {
        name,
        gives,
        must_use,
        exits: false,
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
