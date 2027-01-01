//! Standard-library values with a native Python representation.

use crate::stdlib::ROOT;

/// The module and class of a standard value, or its recursive stub alias.
pub fn python_value(path: &str) -> Option<(&'static str, &'static str)> {
    Some(match path.strip_prefix(ROOT)? {
        "::datetime::Date" => ("datetime", "date"),
        "::datetime::DateTime" => ("datetime", "datetime"),
        "::datetime::TimeDelta" => ("datetime", "timedelta"),
        "::decimal::Decimal" => ("decimal", "Decimal"),
        "::uuid::Uuid" => ("uuid", "UUID"),
        "::json::Json" => ("", "JsonValue"),
        _ => return None,
    })
}
