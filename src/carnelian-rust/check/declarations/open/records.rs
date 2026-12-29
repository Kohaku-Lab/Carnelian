//! The concrete types a library function can read and write.

use std::collections::HashSet;

use crate::check::checker::Checker;
use crate::diagnostics::Kind;
use crate::program::is_public;
use crate::source::Span;
use crate::stdlib::{conversion, Direction, ROOT};
use crate::types::Type;

impl Checker {
    /// Checks a record conversion after the call has selected its type.
    pub(super) fn record_call(&mut self, function: &str, ty: &Type, span: Span) {
        let Some((path, name)) = function.rsplit_once("::") else { return };
        let Some(module) = path.strip_prefix(ROOT).and_then(|s| s.strip_prefix("::")) else {
            return;
        };
        let Some(direction) = conversion(module, name) else { return };

        let mut seen = HashSet::new();
        self.record_type(ty, direction, span, &mut seen);
    }

    /// Checks each nested type once and requests the corresponding Rust implementations.
    fn record_type(
        &mut self,
        ty: &Type,
        direction: Direction,
        span: Span,
        seen: &mut HashSet<String>,
    ) {
        match ty {
            Type::Int | Type::Float | Type::Str | Type::Bool | Type::Broken => (),
            Type::Enum(one) if one.name == "__crn_std::json::Json" => (),

            Type::Maybe(item) | Type::List(item) => self.record_type(item, direction, span, seen),
            Type::Dict(key, item) if **key == Type::Str => {
                self.record_type(item, direction, span, seen)
            }

            Type::Class(name, args)
                if args.is_empty()
                    && !self.errors.contains(name)
                    && (!name.contains("::") || name.starts_with("super::")) =>
            {
                if !seen.insert(name.clone()) {
                    return;
                }
                self.record_class(name, direction, span, seen);
            }
            _ => self.wrong(Kind::Type, span, format!("{ty} cannot be represented in JSON")),
        }
    }

    /// Checks construction and the public fields of a record class.
    fn record_class(
        &mut self,
        name: &str,
        direction: Direction,
        span: Span,
        seen: &mut HashSet<String>,
    ) {
        let Some(head) = self.heads.get(name) else { return };
        let required_private =
            head.params.iter().any(|p| !is_public(&p.name) && p.default.is_none());

        if direction == Direction::Read && (head.makes.is_some() || required_private) {
            let reason =
                if head.makes.is_some() { "has its own __init__" } else { "needs a private field" };
            let message = format!("{} {reason}", head.gives);
            return self.wrong_type(
                span,
                message,
                "read a class with public fields first",
                "parse_json[Data](text)".into(),
            );
        }

        let fields = head.params.clone();
        self.records.insert((name.to_owned(), direction));
        for field in fields.iter().filter(|p| is_public(&p.name)) {
            self.record_type(&field.ty, direction, span, seen);
        }
    }
}
