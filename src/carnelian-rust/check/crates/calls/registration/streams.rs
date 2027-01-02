//! Ordered streams of fallible async calls from the futures-util crate.

use crate::check::checker::{Checker, Head};
use crate::check::crates::calls::{Called, Written};
use crate::check::crates::traits::shape_of;
use crate::diagnostics::Kind;
use crate::imports::{Bounds, CallKind, Closure, Receiver, Shape};
use crate::program::{Expr, ExprKind, RustCall, RustName};
use crate::syntax::tree;
use crate::types::{Foreign, Signature, Taken, Type};

/// The stream over a finite iterator.
const ITER: &str = "futures_util::stream::Iter";
/// The stream that invokes a callback as items are pulled.
const MAP: &str = "futures_util::stream::Map";
/// The ordered window of futures.
const BUFFERED: &str = "futures_util::stream::Buffered";

/// An adapter holding the source stream and its item type or callback.
fn adapter(path: &str, args: Vec<Type>, borrows: bool) -> Type {
    Type::Rust(Box::new(Foreign { path: path.into(), args, borrows, ..Foreign::default() }))
}

/// A concrete Rust stream call, including any previously borrowed captures.
pub(super) fn operation(name: RustName, of: Option<Expr>, gives: &Type) -> RustCall {
    RustCall {
        name,
        receiver: of.as_ref().map(|_| Receiver::UsesUp),
        of,
        gives: shape_of(gives),
        args: vec![],
        takes: vec![],

        is_async: false,
        raises: false,
        must_use: None,
        exits: false,
        types: vec![],
        borrows: vec![],
        looks_into: vec![],
        temporary: None,
    }
}

impl Checker {
    /// A finite stream obtained by consuming a Rust vector.
    pub(super) fn stream_source(
        &mut self,
        called: &Called,
        how: Written,
    ) -> Option<(ExprKind, Type)> {
        let RustName::Path(path) = &called.path else { return None };
        if path != "futures_util::stream::iter" {
            return None;
        }
        let [arg] = how.args else { return None };
        if arg.name.is_some() || how.brackets.is_some() {
            return None;
        }
        let data = self.value(&arg.value);
        let Type::List(item) = &data.ty else {
            self.wrong(Kind::Type, arg.value.span, "give stream.iter a list");
            return Some(self.broken());
        };

        if !matches!(**item, Type::Int | Type::Str | Type::Float | Type::Bool) {
            self.wrong(Kind::Type, arg.value.span, "the stream needs a list of plain values");
            return Some(self.broken());
        }
        let iter = adapter("std::vec::IntoIter", vec![*item.clone()], false);
        let ty = adapter(ITER, vec![iter], false);
        let mut call = operation(called.path.clone(), None, &ty);
        call.takes.push(shape_of(&data.ty));
        call.args.push(data);
        Some((ExprKind::Rust(Box::new(call)), ty))
    }

    /// Methods of the imported extension traits for streams with known item types.
    pub fn stream_method(
        &mut self,
        of: &Expr,
        name: &tree::Name,
        how: Written,
    ) -> Option<(ExprKind, Type)> {
        let method = name.text.as_str();
        let path = of.ty.foreign()?.path.as_str();
        let usage = match (path, method) {
            (ITER, "map") | (MAP, "buffered") => "StreamExt",
            (BUFFERED, "try_collect") => "TryStreamExt",
            _ => return None,
        };

        let imported = self.taken.keys().filter_map(|key| self.taken_trait(key)).find(|path| {
            (*path == format!("futures_util::{usage}")
                || *path == format!("futures_util::stream::{usage}"))
                && self.trait_at(path).is_some_and(|methods| methods.contains_key(method))
        });

        let Some(imported) = imported else {
            self.wrong(
                Kind::Type,
                name.span,
                format!("import `futures_util::{usage}` to use `{method}`"),
            );
            return Some(self.broken());
        };

        let call = RustName::OfTrait(imported.into(), method.into());
        if !self.takes_stream(of, how.call.span.end) {
            return Some(self.broken());
        }
        let result = match method {
            "map" => self.map_work(call, of, how),
            "buffered" => self.buffer_work(call, of, how),
            _ => self.try_collect(call, of, how),
        };

        Some(result.unwrap_or_else(|why| {
            self.wrong(Kind::Type, name.span, why);
            self.broken()
        }))
    }

    /// A stream is moved once, in the same block that holds it.
    fn takes_stream(&mut self, of: &Expr, end: usize) -> bool {
        let Some(id) = of.root() else { return true };
        if matches!(of.kind, ExprKind::Local(_)) {
            let var = &self.vars[id];
            let local = self.names.get(&var.name).is_some_and(|one| one.depth == self.depth);
            if !local || self.loops.iter().any(|one| one.span.start > var.site) {
                self.wrong(Kind::Type, of.span, "consume the stream in the block that created it");
                return false;
            }
            self.hands_on(of, end);
        }
        true
    }

    /// A mapper whose direct result will have to be consumed as a future.
    fn map_work(
        &mut self,
        name: RustName,
        of: &Expr,
        how: Written,
    ) -> Result<(ExprKind, Type), &'static str> {
        let (arg, lambda) = self.mapper_input(how)?;
        let source = of.ty.foreign().and_then(|s| s.args.first());
        let item = source.and_then(Type::foreign).and_then(|i| i.args.first());
        let item = item.ok_or("a stream with an unknown item type")?;
        let param = Taken { ty: item.clone(), is_open: false, is_own: true, mutable: false };

        let guide = Type::Function(Box::new(Signature {
            takes: vec![param],
            gives: Type::None,
            raises: vec![],
            failure: None,
        }));

        let outer = self.work.expected.replace(lambda.value.span);
        let value = self.value_as(arg, Some(&guide));
        self.work.expected = outer;
        let (ExprKind::Closure(closure), Type::Function(sig)) = (&value.kind, &value.ty) else {
            return Err("a stream mapper needs a direct lambda");
        };
        sig.gives.work_output().ok_or("return an async call directly from the mapper")?;
        self.work.pending.insert(how.call.span.end, lambda.value.span);

        let ty = adapter(MAP, vec![of.ty.clone(), value.ty.clone()], true);
        let mut call = operation(name, Some(of.clone()), &ty);
        if closure
            .looks
            .iter()
            .any(|arg| arg.ty.can_change() || arg.ty.foreign().is_some_and(|f| f.borrows))
        {
            return Err("capture plain values or a read-only Rust object in a stream mapper");
        }
        self.lists.borrowed = true;
        call.looks_into = closure.looks.iter().filter_map(Expr::root).collect();
        call.borrows = vec![1];

        let bounds = Bounds { kind: CallKind::FnMut, ..Bounds::default() };
        let callback = Closure {
            bounds,
            takes: vec![shape_of(item)],
            gives: shape_of(&sig.gives),
            raises: None,
        };
        call.takes.push(Shape::Function(Box::new(callback)));
        call.args.push(value);
        Ok((ExprKind::Rust(Box::new(call)), ty))
    }

    /// A single lambda without any enclosing expression that could store a future.
    fn mapper_input<'a>(
        &self,
        how: Written<'a>,
    ) -> Result<(&'a tree::Expr, &'a tree::Lambda), &'static str> {
        let why = "write `.map(lambda item: work(item))`";
        let [arg] = how.args else { return Err(why) };
        let tree::ExprKind::Lambda(lambda) = &arg.value.kind else { return Err(why) };
        if arg.name.is_some()
            || how.brackets.is_some()
            || !matches!(lambda.value.kind, tree::ExprKind::Call { .. })
        {
            return Err(why);
        }
        Ok((&arg.value, lambda))
    }

    /// The ordered window that demands a future for every item it pulls.
    fn buffer_work(
        &mut self,
        name: RustName,
        of: &Expr,
        how: Written,
    ) -> Result<(ExprKind, Type), &'static str> {
        let why = "give `buffered` a positive worker count";
        let [arg] = how.args else { return Err(why) };
        if arg.name.is_some() || how.brackets.is_some() {
            return Err(why);
        }
        let count = self.expected(&arg.value, &Type::Int, |_| why.into());
        let id =
            self.work.origin(of).ok_or("use the name holding this stream after its transfer")?;
        self.work.pending.remove(&id).ok_or("this stream has already been consumed")?;
        if matches!(count.kind, ExprKind::Int(n) if n <= 0) {
            return Err(why);
        }

        self.work.windows.insert(how.call.span.end, self.depth);
        let ty = adapter(BUFFERED, vec![of.ty.clone()], true);
        let mut call = operation(name, Some(of.clone()), &ty);
        call.borrows.push(0);
        call.looks_into = self.owners(of).into_iter().collect();
        call.takes.push(Shape::Int("usize".into()));
        call.args.push(count);
        Ok((ExprKind::Rust(Box::new(call)), ty))
    }

    /// The first error in input order or all results in the expected list.
    fn try_collect(
        &mut self,
        name: RustName,
        of: &Expr,
        how: Written,
    ) -> Result<(ExprKind, Type), &'static str> {
        if !how.args.is_empty() || how.brackets.is_some() {
            return Err("write `try_collect()`");
        }
        let unknown = "use an ordered stream of fallible calls";
        let id = self.work.origin(of).ok_or("use the name holding this window")?;
        if self.work.windows.remove(&id) != Some(self.depth) {
            return Err("consume this window once in the block that created it");
        }

        let adapter = of.ty.foreign().and_then(|s| s.args.first()).and_then(Type::foreign);
        let Some(Type::Function(mapper)) = adapter.and_then(|s| s.args.get(1)) else {
            return Err(unknown);
        };

        let work = mapper.gives.work_output().ok_or(unknown)?;
        if work.raises.len() != 1 {
            return Err(unknown);
        }

        let gives = Type::List(Box::new(work.gives.clone()));
        if how.wanted != Some(&gives) {
            return Err("give try_collect a list of the successful result type");
        }

        let mut call = operation(name, Some(of.clone()), &gives);
        call.is_async = true;
        call.raises = true;
        let head = Head { gives, is_async: true, raises: work.raises.clone(), ..Head::default() };
        Ok(self.called(ExprKind::Rust(Box::new(call)), &head, vec![], how.call))
    }
}
