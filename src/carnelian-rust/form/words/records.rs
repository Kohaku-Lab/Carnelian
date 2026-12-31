//! The record conversions and field names that belong to a declaration.

use std::collections::BTreeSet;

use crate::form::rust::{Expr, Field, Helper, Record, RecordField};
use crate::program::{is_public, Class, Param, Program};
use crate::stdlib::{field_parser, Direction};
use crate::types::Type;

/// Only the directions in which this class or enum is used.
pub fn record(program: &Program, name: &str) -> Record {
    let needs = |direction| program.records.contains(&(name.to_owned(), direction));
    Record {
        from_json: needs(Direction::FromJson),
        to_json: needs(Direction::ToJson),
        from_csv: needs(Direction::FromCsv),
        to_csv: needs(Direction::ToCsv),
        from_sqlite: needs(Direction::FromSqlite),
        to_sqlite: needs(Direction::ToSqlite),
        ..Record::default()
    }
}

/// Public fields in declaration order, or the parser of a library scalar.
pub fn fields(
    record: &mut Record,
    file: &str,
    class: &Class,
    fields: &[Field],
    mut default: impl FnMut(&Param) -> Option<Expr>,
) {
    let reads = record.from_json || record.from_csv || record.from_sqlite;
    if !reads && !record.to_json && !record.to_csv && !record.to_sqlite {
        return;
    }
    if let Some(module) = file.strip_prefix("std/").and_then(|s| s.strip_suffix(".crn")) {
        record.parser = field_parser(module, &class.name);
        return;
    }

    record.fields = class
        .fields
        .iter()
        .zip(fields)
        .filter(|(p, _)| is_public(&p.name))
        .map(|(param, field)| RecordField {
            name: param.name.clone(),
            rust: field.path.clone(),
            default: if reads { default(param) } else { None },
            optional: matches!(param.ty, Type::Maybe(_)),
        })
        .collect();
}

/// The generic parameter and helpers for a record operation in the standard library.
pub fn record_bound(
    file: &str,
    class: Option<&str>,
    function: &str,
    helpers: &mut BTreeSet<Helper>,
) -> Option<String> {
    let direction = Direction::declared(file, class, function)?;
    if file == "std/json.crn" {
        helpers.insert(Helper::JsonRecords);
    }
    if file != "std/http.crn" && matches!(direction, Direction::ToJson | Direction::ToCsv) {
        helpers.insert(Helper::FloatText);
    }
    Some(format!("<T: carnelian_std::{direction:?}>"))
}
