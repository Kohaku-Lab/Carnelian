//! Methods of the two halves of a stream with a sink.

use crate::check::checker::Checker;
use crate::check::crates::traits::{fits, shape_of, with_types, DEEP};
use crate::imports::{Callable, Receiver, Shape, Signature};
use crate::syntax::tree;
use crate::types::{Chosen, Foreign, Type};

/// The sending half of a split connection.
const SINK: &str = "futures_util::stream::SplitSink";
/// The receiving half of a split connection.
const STREAM: &str = "futures_util::stream::SplitStream";

impl Checker {
    /// A concrete extension method or another trait method on the receiver.
    pub(in crate::check::crates::calls) fn imported_method(
        &self,
        of: &Type,
        ty: &Foreign,
        name: &str,
    ) -> Option<(String, Callable)> {
        self.socket_method(of, name).or_else(|| self.of_a_trait(self.traits_of(ty), name))
    }

    /// A diagnostic for a missing trait or method.
    pub(in crate::check::crates::calls) fn missing_method(
        &mut self,
        of: &Type,
        ty: &Foreign,
        name: &tree::Name,
    ) -> (crate::program::ExprKind, Type) {
        if !self.suggest_trait(of, name) {
            self.no_function_of(&ty.path, name, &self.traits_of(ty));
        }
        self.broken()
    }

    /// Both halves are stateful: sending and receiving require mutable access.
    pub fn is_split_half(&self, ty: &crate::types::Foreign) -> bool {
        matches!(ty.path.as_str(), SINK | STREAM)
    }

    /// A method supplied by an imported extension trait with its item and error resolved.
    fn socket_method(&self, ty: &Type, name: &str) -> Option<(String, Callable)> {
        let extension = match name {
            "split" => "StreamExt",
            "send" => "SinkExt",
            "try_next" => "TryStreamExt",
            _ => return None,
        };
        let mut paths = self.taken.keys().filter_map(|n| self.taken_trait(n));
        let path = paths.find(|p| {
            p.starts_with("futures_util::") && p.rsplit("::").next() == Some(extension)
        })?;
        self.trait_at(path)?.get(name)?;

        let receiver = ty.foreign()?;
        let sig = match (name, receiver.path.as_str(), receiver.args.as_slice()) {
            ("split", _, _) => self.split_stream(ty)?,
            ("send", SINK, [source, item]) => self.send_item(source, item)?,
            ("try_next", STREAM, [source]) => self.read_item(source)?,
            _ => return None,
        };
        Some((path.to_owned(), Ok(sig)))
    }

    /// The unique concrete input and failure type of the sink, without guessing among impls.
    fn sink_types(&self, source: &Type) -> Option<(Shape, Shape)> {
        let mut result = None;
        for rule in
            self.all_apis().flat_map(|api| &api.impls).filter(|r| r.of == "futures_sink::Sink")
        {
            let mut known = Chosen::new();
            if !fits(&rule.target, source, &mut known) || !self.meets(&rule.open, &known, DEEP) {
                continue;
            }

            let input = with_types(rule.item.as_ref()?, &known);
            let error = with_types(rule.associated.get("Error")?, &known);
            let pair = (input, error);
            if result.as_ref().is_some_and(|other| other != &pair) {
                return None;
            }
            result = Some(pair);
        }
        result
    }

    /// The socket must provide both operations before it is consumed by `split`.
    fn split_stream(&self, source: &Type) -> Option<Signature> {
        self.rule_for(source, "futures_core::stream::Stream", DEEP)?;
        let (item, _) = self.sink_types(source)?;
        let source = shape_of(source);
        let writer = Shape::Type(SINK.into(), vec![source.clone(), item]);
        let reader = Shape::Type(STREAM.into(), vec![source]);
        let pair = Shape::Tuple(vec![writer, reader]);
        Some(Signature::direct(Some(Receiver::UsesUp), pair))
    }

    /// The sending half accepts exactly the sink's item and reports its error when awaited.
    fn send_item(&self, source: &Type, item: &Type) -> Option<Signature> {
        let (input, error) = self.sink_types(source)?;
        if input != shape_of(item) {
            return None;
        }
        let mut sig = fallible(Shape::Nothing, &error)?;
        sig.params.push(("item".into(), input));
        Some(sig)
    }

    /// A stream of results yields an optional item or one error on every successful poll.
    fn read_item(&self, source: &Type) -> Option<Signature> {
        let (rule, chosen) = self.rule_for(source, "futures_core::stream::Stream", DEEP)?;
        let Shape::Type(result, parts) = with_types(rule.associated.get("Item")?, &chosen) else {
            return None;
        };
        let [ok, error] = parts.as_slice() else { return None };
        if result != "core::result::Result" {
            return None;
        }
        fallible(Shape::Maybe(Box::new(ok.clone())), error)
    }
}

/// The concrete result of a method that borrows its receiver only until it finishes.
fn fallible(output: Shape, error: &Shape) -> Option<Signature> {
    let Shape::Type(name, args) = error else { return None };
    let mut sig = Signature::direct(Some(Receiver::Changes), output);
    sig.raises = Some(name.clone());
    sig.error_args = args.clone();
    sig.is_async = true;
    Some(sig)
}
