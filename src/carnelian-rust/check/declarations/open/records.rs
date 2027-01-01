//! The concrete types a library function can read and write.

use std::collections::HashSet;

use crate::check::checker::Checker;
use crate::diagnostics::Kind;
use crate::program::{is_public, Ask};
use crate::source::Span;
use crate::stdlib::{conversion, field_parser, Direction, ROOT};
use crate::types::{Size, Type};

impl Checker {
    /// Checks a record conversion after the call has selected its type.
    pub(super) fn record_call(&mut self, key: &(Option<String>, String), ty: &Type, span: Span) {
        let (path, name) = match &key.0 {
            Some(class) => (class.as_str(), key.1.as_str()),
            None => match key.1.rsplit_once("::") {
                Some(pair) => pair,
                None => return,
            },
        };
        let Some(module) = path.strip_prefix(ROOT).and_then(|s| s.strip_prefix("::")) else {
            return;
        };
        let Some(direction) = conversion(module, name) else { return };

        // A generic library entry point can forward its own record type to the same conversion.
        if let Type::Param(one) = ty {
            let own = Direction::declared(&self.own_source.name, self.at.0.as_deref(), &self.at.1);
            if one.name == "T" && own == Some(direction) {
                return;
            }
        }
        if direction == Direction::ToJson {
            self.asks(ty, Ask::Written, span);
        }
        let mut seen = HashSet::new();
        self.record_type(ty, direction, span, &mut seen);
    }

    /// Whether a value can stand in a record. This asks nobody for anything.
    pub fn can_record(&mut self, ty: &Type, direction: Direction) -> bool {
        let (records, found) = (self.records.clone(), self.found.len());
        self.record_type(ty, direction, Span::default(), &mut HashSet::new());
        let is_right = self.found.len() == found;
        self.found.truncate(found);
        self.records = records;
        is_right
    }

    /// Checks single fields and requests the named conversions in their defining files.
    pub(crate) fn record_scalar(&mut self, ty: &Type, direction: Direction) -> bool {
        let name = match ty {
            Type::Int | Type::BigInt | Type::Float | Type::Str | Type::Bool | Type::Broken => {
                return true
            }
            Type::Bytes => return matches!(direction, Direction::FromSqlite | Direction::ToSqlite),
            Type::Sized(Size::I32 | Size::F32 | Size::I64 | Size::F64) => {
                return !matches!(direction, Direction::FromCsv | Direction::ToCsv);
            }

            Type::Class(name, _) => {
                let Some((module, class)) = name.rsplit_once("::") else { return false };
                let Some(module) = module.strip_prefix("__crn_std::") else { return false };
                if field_parser(module, class).is_none() {
                    return false;
                }
                &name.path
            }

            Type::Enum(one) if one.members.is_empty() => {
                let Some(variants) = self.variants.get(&one.name) else { return false };
                if variants.iter().any(|(_, head)| !head.params.is_empty()) {
                    return false;
                }
                &one.name
            }
            _ => return false,
        };
        self.records.insert((name.clone(), direction));
        true
    }

    /// Checks each nested type once and requests the corresponding Rust implementations.
    fn record_type(
        &mut self,
        ty: &Type,
        direction: Direction,
        span: Span,
        seen: &mut HashSet<String>,
    ) {
        let csv = matches!(direction, Direction::FromCsv | Direction::ToCsv);
        if csv && !matches!(ty, Type::Class(_, _) | Type::Broken) {
            return self.wrong(Kind::Type, span, format!("a CSV row needs a class, not {ty}"));
        }

        let sqlite = direction == Direction::FromSqlite;
        let scalar = if sqlite { ty.bare() } else { ty };
        if !csv && self.record_scalar(scalar, direction) {
            return;
        }
        if sqlite && !matches!(ty, Type::Class(..)) {
            let why = format!("SQLite needs a scalar or a row class, not {ty}");
            return self.wrong(Kind::Type, span, why);
        }

        match ty {
            Type::Enum(one) if one.name == "__crn_std::json::Json" => (),

            Type::Own(item) | Type::Maybe(item) | Type::List(item) => {
                self.record_type(item, direction, span, seen)
            }
            Type::Dict(key, item) if **key == Type::Str => {
                self.record_type(item, direction, span, seen)
            }

            Type::Class(name, args)
                if args.is_empty()
                    && !name.is_error
                    && (!name.contains("::") || name.starts_with("super::")) =>
            {
                if !seen.insert(name.path.clone()) {
                    return;
                }
                self.record_class(name, direction, span, seen);
            }

            _ => {
                let format = direction.format();
                self.wrong(Kind::Type, span, format!("{ty} cannot be represented in {format}"))
            }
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

        let format = direction.format();
        let reads =
            matches!(direction, Direction::FromJson | Direction::FromCsv | Direction::FromSqlite);

        if reads && (head.makes.is_some() || required_private) {
            let reason =
                if head.makes.is_some() { "has its own __init__" } else { "needs a private field" };
            let message = format!("{} {reason}", head.gives);
            let write = match direction {
                Direction::FromSqlite => "db.rows[Data](statement)",
                Direction::FromCsv => "parse_csv[Data](text)",
                _ => "parse_json[Data](text)",
            };
            let repair = "read a class with public fields first";
            return self.wrong_type(span, message, repair, write.into());
        }

        let fields: Vec<_> = head.params.iter().filter(|p| is_public(&p.name)).cloned().collect();
        let flat = !matches!(direction, Direction::FromJson | Direction::ToJson);
        if flat && fields.is_empty() {
            return self.wrong(
                Kind::Type,
                span,
                format!("a {format} row needs at least one public field"),
            );
        }
        self.records.insert((name.to_owned(), direction));

        for field in fields {
            if !flat {
                self.record_type(&field.ty, direction, span, seen);
            } else if !self.record_scalar(field.ty.bare(), direction) {
                let message = format!("{format} field `{}` has type {}", field.name, field.ty);
                let hint = "use str, int, float, bool or their optional types";
                self.wrong(Kind::Type, span, format!("{message}; {hint}"));
            }
        }
    }
}
