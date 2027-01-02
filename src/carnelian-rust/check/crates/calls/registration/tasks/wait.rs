//! Awaiting a name that holds a Rust Future.

use crate::check::checker::Checker;
use crate::check::crates::calls::{Called, Written};
use crate::check::crates::traits::{with_types, DEEP};
use crate::imports::{Receiver, Shape, Signature};
use crate::program::{ExprKind, RustName};
use crate::syntax::{tree, write_value};
use crate::types::{Chosen, Type};

impl Checker {
    /// A wait consumes the future and handles its result as an ordinary async Rust call.
    pub fn wait_on_name(&mut self, inner: &tree::Expr, wanted: Option<&Type>) -> (ExprKind, Type) {
        let of = self.value(inner);
        if of.ty == Type::Broken {
            return self.broken();
        }

        let Some(output) = self.future_output(&of.ty) else {
            let message = format!(
                "`{}` is already a value of type `{}`; there is nothing to wait for",
                write_value(inner),
                of.ty
            );
            self.wrong_type(inner.span, message, "remove `await`", write_value(inner));
            return self.broken();
        };

        let called =
            Called { path: RustName::Future, name: "await", of: Some(of), known: Chosen::new() };
        let written = Written { call: inner, args: &[], brackets: None, wanted };
        let before = self.awaiting.replace(inner.span);
        let made = self.ordinary_call(called, &wait_signature(output), written, None);
        self.awaiting = before;
        made
    }

    /// The associated Output of the standard Future implementation on a concrete foreign type.
    fn future_output(&self, ty: &Type) -> Option<Shape> {
        ty.foreign()?;
        let paths = ["core::future::future::Future", "core::future::Future", "std::future::Future"];
        let (rule, chosen) = paths.into_iter().find_map(|path| self.rule_for(ty, path, DEEP))?;
        Some(with_types(rule.associated.get("Output")?, &chosen))
    }
}

/// A single Result layer becomes a possible error of the wait.
fn wait_signature(output: Shape) -> Result<Signature, String> {
    let mut sig = Signature::direct(Some(Receiver::UsesUp), Shape::Nothing);
    sig.is_async = true;

    if let Shape::Type(path, parts) = &output {
        if path == "core::result::Result" {
            let [value, Shape::Type(error, args)] = parts.as_slice() else {
                return Err(
                    "this wait can fail with an unsupported error; handle it inside the task"
                        .into(),
                );
            };

            if matches!(value, Shape::Type(p, _) if p == path) {
                return Err(
                    "both the task and the wait can fail; handle the task's error inside it".into(),
                );
            }

            sig.raises = Some(error.clone());
            sig.error_args = args.clone();
            sig.gives = value.clone();
            return Ok(sig);
        }
    }
    sig.gives = output;
    Ok(sig)
}
