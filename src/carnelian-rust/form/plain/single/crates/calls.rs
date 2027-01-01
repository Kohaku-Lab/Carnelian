//! The Rust name of a callable and the call with its arguments in their original order.

use crate::form::plain::{count, Plain};
use crate::form::questions::agree;
use crate::form::rust::{printed, Expr, Helper, StmtKind};
use crate::homes::{Home, Uses};
use crate::imports::{Receiver, Shape};
use crate::layout;
use crate::program::{ExprKind, FileCall, RustCall, RustName};
use crate::steps::{Does, Line, Slot, Step};
use crate::types::Type;

/// Let the collection determine the item type before Rust dereferences its pointer.
fn indexed_pointer(call: &RustCall) -> bool {
    let Some(receiver) = &call.of else { return false };
    let (ExprKind::Index { of, .. } | ExprKind::Entry { of, .. }) = &receiver.kind else {
        return false;
    };
    matches!(of.ty, Type::List(_) | Type::Dict(..)) && receiver.ty.atomic_state()
}

/// The one evaluation of a dynamically chosen atomic ordering.
fn guard_order(value: &mut Expr, invalid: &[&str], place: &str) {
    let choices = invalid.iter().map(|s| format!("std::sync::atomic::Ordering::{s}"));
    let choices = choices.collect::<Vec<_>>().join(" | ");
    let message = format!("{place}: invalid atomic ordering");
    let body = format!(" {{ {choices} => panic!(\"{{}}\", {message:?}), order => order }}");
    let input = std::mem::replace(value, Expr::Unit);
    *value = Expr::Written(vec![Ok("match ".to_owned()), Err(input), Ok(body)]);
}

impl Plain<'_> {
    /// An unconverted future for a cooperative wait or an asynchronous group.
    pub(in crate::form::plain) fn pending_call(&mut self, line: &Line) -> Expr {
        match &line.step {
            Step::Call { does: Does::Crate(call), args, .. }
            | Step::Try { does: Does::Crate(call), args, .. }
                if call.is_async =>
            {
                self.raw_crate(line, call, args).awaited()
            }
            _ => self.made(line),
        }
    }

    /// A completed job, with a Rust conversion only for the value of a resumed future.
    pub(in crate::form::plain::single) fn joined_call(
        &mut self,
        line: &Line,
        does: &Does,
    ) -> Option<Expr> {
        if let Some(name) = self.jobs.joined.remove(&line.number) {
            return Some(Expr::Name(name));
        }
        let value = Expr::Name(self.jobs.resumed.remove(&line.number)?);
        Some(match does {
            Does::Crate(call) if call.is_async => self.finished_crate(line, call, value),
            _ => value,
        })
    }

    /// A crate call and the conversion of its successful result.
    pub(in crate::form::plain::single) fn of_crate(
        &mut self,
        line: &Line,
        call: &RustCall,
        args: &[Slot],
    ) -> Expr {
        let made = self.raw_crate(line, call, args);
        let made = if call.is_async { made.awaited() } else { made };
        self.finished_crate(line, call, made)
    }

    /// The Rust call, before awaiting it or converting its result.
    fn raw_crate(&mut self, line: &Line, call: &RustCall, args: &[Slot]) -> Expr {
        let offset = usize::from(call.receiver.is_some());
        if args.len() != call.takes.len() + offset || call.args.len() != call.takes.len() {
            return self.no_rust("a crate call with missing inputs");
        }

        let uses = Uses::of(self.body, &line.step);
        let mut inputs = Vec::with_capacity(args.len());
        if offset == 1 {
            let of = self.given_as(line, 0, uses.wants[0].1);
            inputs.push(self.receiver_of(call, args[0], of));
        }

        let arguments = call.args.iter().zip(&call.takes);
        for (at, (source, shape)) in (offset..).zip(arguments) {
            let value = self.given_as(line, at, uses.wants[at].1);
            let before = count(&value);
            let value = self.crate_arg(source, shape, args[at], value);
            self.note_crossing(&value, before, args[at]);
            inputs.push(value);
        }

        if let Some((at, invalid)) = call.ordering() {
            if call.named_order(at).is_none() {
                let place = self.places.site(line.span);
                guard_order(&mut inputs[at + offset], invalid, &place);
            }
        }

        if let Some(at) = call.positive_window() {
            let why =
                format!("{}: buffered needs a positive worker count", self.places.site(line.span));
            let count = std::mem::replace(&mut inputs[at], Expr::Unit);
            let arms = format!(" {{ 0 => panic!(\"{{}}\", {why:?}), n => n }}");
            inputs[at] = Expr::Written(vec![Ok("match ".into()), Err(count), Ok(arms)]);
        }
        self.applied(call, inputs)
    }

    /// The receiver in the representation that its method expects.
    fn receiver_of(&mut self, call: &RustCall, slot: Slot, of: Expr) -> Expr {
        if call.receiver == Some(Receiver::UsesUp) && self.copy_from_handle(slot) {
            self.inside(slot).deref()
        } else if matches!(call.name, RustName::OfTrait(..))
            && self.body.slots[slot].ty == Type::Str
        {
            Expr::Written(vec![Ok("(".into()), Err(of), Ok(") as &str".into())])
        } else if call.uses_handle() && call.receiver == Some(Receiver::Changes) {
            Expr::BorrowMut(Box::new(of))
        } else {
            of
        }
    }

    /// The conversion after a crate call has completed, including a resumed wait.
    pub(in crate::form::plain::single) fn finished_crate(
        &mut self,
        line: &Line,
        call: &RustCall,
        made: Expr,
    ) -> Expr {
        let Some(into) = target(line) else { return made };
        let before = count(&made);
        let made = self.crate_result(into, made, &call.gives, call.raises);
        self.note_crossing(&made, before, into);
        made
    }

    /// An explicit discard still evaluates a copyable argument once.
    fn applied(&mut self, call: &RustCall, mut args: Vec<Expr>) -> Expr {
        if matches!(&call.name, RustName::Path(p) if p == "std::mem::drop")
            && !call.drops_resource()
        {
            if let Some(value) = args.pop() {
                return Expr::Written(vec![Ok("{ let _ = ".into()), Err(value), Ok("; }".into())]);
            }
        }

        if let RustName::Path(path) = &call.name {
            if path.ends_with('!') && args.len() == 1 {
                let message = StmtKind::Let {
                    mutable: false,
                    name: "message".to_owned(),
                    ty: None,
                    value: args.pop(),
                };

                let args = vec![Expr::Text("{}".into()), Expr::name("message")];
                let log = Expr::Call { function: path.clone(), args };
                return Expr::block(vec![self.at_hand(message)], log);
            }
        }
        let made = self.rust_call(call, args);

        // What it gives is known by its own signature.
        let name = match &made {
            Expr::Call { function, .. } => function.clone(),
            Expr::Method { name, .. } => format!(".{}", printed(name)),
            _ => return made,
        };
        let is_text = call.gives == Shape::OwnText && !call.raises && !call.is_async;
        agree(&mut self.told.texts, name, is_text);
        made
    }

    /// A registration taking a named function by value.
    fn register_handler(&self, path: &str, handler: &str) -> Expr {
        let name = self.program.handlers.get(handler).map_or(handler, String::as_str);
        Expr::call(path, Expr::name(&layout::name(name)))
    }

    /// The path of a type with its default or explicit arguments.
    fn named_type(path: &str, types: Option<&[Type]>) -> String {
        match types {
            None => path.to_owned(),
            Some([]) => format!("<{path}>"),
            Some(types) => {
                let types = types.iter().map(|ty| layout::rust(ty, Home::Own));
                format!("{path}::<{}>", types.collect::<Vec<_>>().join(", "))
            }
        }
    }

    /// A function, method, associated item or field.
    fn rust_call(&mut self, call: &RustCall, mut args: Vec<Expr>) -> Expr {
        let types = generic_args(&call.types);
        let path = match &call.name {
            RustName::Path(path) | RustName::Tuple(path) => path.clone(),
            RustName::Constant(path) => return Expr::name(path),
            RustName::Handler(path, handler) => return self.register_handler(path, handler),
            RustName::OfTrait(path, name) => format!("{path}::{}", layout::name(name)),
            RustName::Associated(ty, path, name) => {
                let ty = layout::rust(ty, Home::Own);
                format!("<{ty} as {path}>::{}", layout::name(name))
            }

            RustName::OfType(_, _, name) if indexed_pointer(call) => {
                return foreign(args.remove(0).receiver(), &layout::name(name), args);
            }
            RustName::OfType(path, types, name) => {
                let ty = Self::named_type(path, types.as_deref());
                format!("{ty}::{}", layout::name(name))
            }

            RustName::Method(name) => {
                let Some(on) = args.first() else { return self.no_rust("a missing Rust receiver") };
                let ty = call.of.as_ref().and_then(|of| of.ty.foreign());
                if call.receiver == Some(Receiver::Looks) && ty.is_some_and(|ty| !ty.is_copy) {
                    if let Expr::Name(name) = on {
                        self.auto_borrow.insert(name.clone());
                    }
                }

                let method = format!("{}{types}", layout::name(name));
                return foreign(args.remove(0).receiver(), &method, args);
            }
            RustName::Field(name) => {
                let Some(of) = args.pop() else { return self.no_rust("a missing Rust field") };
                return Expr::Field { of: Box::new(of), name: layout::field_name(name) };
            }

            RustName::OfFile(what) => return self.file_call(*what, args),
            RustName::Future => {
                return args.pop().unwrap_or_else(|| self.no_rust("a missing future"))
            }
            RustName::Range => {
                let Ok([from, to]) = <[Expr; 2]>::try_from(args) else {
                    return self.no_rust("a Rust range");
                };
                return Expr::Range { from: Box::new(from), to: Some(Box::new(to)) };
            }
        };
        Expr::Call { function: format!("{path}{types}"), args }
    }

    /// A file operation, including the end of a `with` block.
    fn file_call(&mut self, what: FileCall, mut args: Vec<Expr>) -> Expr {
        let helper = match what {
            FileCall::Open => Helper::Open,
            FileCall::Read => Helper::Read,
            FileCall::Write => Helper::Write,
            FileCall::Lines => Helper::Lines,
            FileCall::Close => Helper::Close,
            FileCall::Drop => return Expr::Call { function: "std::mem::drop".to_owned(), args },

            FileCall::Create | FileCall::Append => {
                args.push(Expr::Bool(what == FileCall::Append));
                Helper::OpenTo
            }
        };
        self.help(helper, args)
    }
}

/// The slot for a successful result.
pub(super) fn target(line: &Line) -> Option<Slot> {
    match line.step {
        Step::Call { into, .. } | Step::Try { into, .. } => into,
        _ => None,
    }
}

/// Explicit type arguments. Underscores leave individual types for Rust to infer.
fn generic_args(types: &[Option<Type>]) -> String {
    if types.is_empty() {
        return String::new();
    }
    let one = |ty: &Option<Type>| {
        ty.as_ref().map_or_else(|| "_".to_owned(), |ty| layout::rust(ty, Home::Own))
    };
    format!("::<{}>", types.iter().map(one).collect::<Vec<_>>().join(", "))
}

/// A method of a crate. What has an `as_str` need not be a text that shows itself.
fn foreign(on: Expr, method: &str, args: Vec<Expr>) -> Expr {
    if method == "as_str" {
        on.own_method(method, args)
    } else {
        on.method(method, args)
    }
}
