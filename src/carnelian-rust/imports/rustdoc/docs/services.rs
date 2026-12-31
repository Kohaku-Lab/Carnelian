//! Serving an HTTP router on a TCP listener.

use super::Doc;
use crate::imports::rustdoc::aliases::{failure, types_of};
use crate::imports::rustdoc::open::Scope;
use crate::imports::{Json, Shape, Signature};

/// The closed form of an HTTP service whose router supplies itself for each connection.
pub(super) fn serving(doc: Doc, item: &Json) -> Option<Signature> {
    if doc.written_at(item.get("id"))? != "axum::serve::serve" {
        return None;
    }
    let function = item.get("inner").get("function");
    let signature = function.get("sig");
    let params = signature.get("inputs").items();
    let [listener, service] = params else { return None };
    let server = signature.get("output").get("resolved_path");
    if doc.written_at(server.get("id"))? != "axum::serve::Serve" {
        return None;
    }

    let part = &doc.docs.parts[doc.at];
    let definitions = |path: &str| part.written.get(path).map(|id| part.index.get(id));
    let incoming = definitions("axum::serve::listener::Listener")?;
    let router = definitions("axum::routing::Router")?;
    if !accepts_tcp(doc, incoming) || !handles_requests(doc, router) {
        return None;
    }
    let (_, server) = doc.item(server.get("id"))?;
    let error = output(doc, server)?;

    let state = Shape::Type(doc.path(router.get("id"))?, vec![Shape::Nothing]);
    let socket = Shape::Type("tokio::net::TcpListener".to_owned(), Vec::new());
    let mut sig = Signature::direct(None, Shape::Nothing);
    sig.is_async = true;
    sig.raises = Some(error);
    sig.params.push((listener.items().first()?.text().to_owned(), socket));
    sig.params.push((service.items().first()?.text().to_owned(), state));
    Some(sig)
}

/// Whether this version and feature set includes the TCP listener implementation.
fn accepts_tcp(doc: Doc, listener: &Json) -> bool {
    let implementations = listener.get("inner").get("trait").get("implementations");
    implementations.items().iter().filter_map(|id| doc.item(id)).any(|(doc, item)| {
        let target = item.get("inner").get("impl").get("for").get("resolved_path");
        doc.written_at(target.get("id")).as_deref()
            == Some("tokio::net::tcp::listener::TcpListener")
    })
}

/// Concrete trait blocks on a service, including its default state.
fn implementations<'a>(
    doc: Doc<'a>,
    item: &'a Json,
    name: &'a str,
) -> impl Iterator<Item = &'a Json> {
    let ids = item.get("inner").get("struct").get("impls").items();
    ids.iter().filter_map(move |id| {
        let (_, block) = doc.item(id)?;
        let one = block.get("inner").get("impl");
        let path = doc.written_at(one.get("trait").get("id"))?;
        (path == name && !one.get("is_negative").is_true()).then_some(one)
    })
}

/// The definition of an associated type on a concrete implementation.
fn associated<'a>(doc: Doc<'a>, block: &Json, name: &str) -> Option<&'a Json> {
    let ids = block.get("items").items().iter().filter_map(|id| doc.item(id));
    let (_, item) = ids.into_iter().find(|(_, item)| item.get("name").text() == name)?;
    Some(item.get("inner").get("assoc_type").get("type"))
}

/// A router without missing state handles both incoming connections and requests.
fn handles_requests(doc: Doc, router: &Json) -> bool {
    let (mut incoming, mut request) = (false, false);
    for block in implementations(doc, router, "tower_service::Service") {
        let state = types_of(block.get("for").get("resolved_path"));
        if !matches!(state.as_slice(), [ty] if ty.only().0 == "tuple" && ty.get("tuple").items().is_empty())
        {
            continue;
        }
        let args = types_of(block.get("trait"));
        let [argument] = args.as_slice() else { continue };
        let input = argument.get("resolved_path");
        let Some(response) = associated(doc, block, "Response") else { continue };

        let result = response.get("resolved_path");
        incoming |= doc.written_at(input.get("id")).as_deref()
            == Some("axum::serve::IncomingStream")
            && result.get("id") == router.get("id");
        request |= input.get("path").text() == "Request" && result.get("path").text() == "Response";
    }
    incoming && request
}

/// The actual failure type in `Serve::into_future().await`.
fn output(doc: Doc, server: &Json) -> Option<String> {
    let block = implementations(doc, server, "core::future::into_future::IntoFuture").next()?;
    let ty = associated(doc, block, "Output")?;
    let (unit, error, args) = failure(doc, ty, &Scope::default()).ok()?;
    let empty = unit.only().0 == "tuple" && unit.get("tuple").items().is_empty();
    (empty && args.is_empty()).then_some(error?)
}
