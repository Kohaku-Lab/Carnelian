//! Imports, spacing and the layout of Python stub signatures.

use std::collections::BTreeSet;

use crate::backend::python::stubs::declarations::{HEAD, IMPORTED};
use crate::form::rust::Binding;

/// The line width of generated stubs.
const WIDTH: usize = 100;

/// Every name the module exports to Python.
fn names(all: &[Binding]) -> BTreeSet<&str> {
    let mut names = BTreeSet::new();
    for one in all {
        let classes = one.classes.iter().chain(&one.errors);
        names.extend(classes.map(|one| one.python.as_str()));
        names.extend(one.enums.iter().map(|one| one.python.as_str()));
        names.extend(one.functions.iter().map(|one| one.name.as_str()));
    }
    names
}

/// Adds imports in name order, each alias separately, around names taken by exports.
pub(super) fn imports(all: &[Binding], mut body: String) -> String {
    let taken = names(all);
    let mut head = HEAD.to_owned();
    let json = format!("{IMPORTED}JsonValue");
    if body.contains(&json) {
        let mut name = "JsonValue".to_owned();
        while taken.contains(name.as_str()) {
            name.insert(0, '_');
        }
        let scalar = "bool | int | float | str";
        let alias=format!("{name}: {IMPORTED}TypeAlias = {scalar} | list[\"{name}\"] | dict[str, \"{name}\"] | None");
        body = format!("{alias}\n\n{}", body.replace(&json, &name));
    }

    for (module, group) in [
        (
            "collections.abc",
            &["Iterator", "Mapping", "MutableMapping", "MutableSequence", "Sequence", "Set"][..],
        ),
        ("datetime", &["datetime", "date", "timedelta"][..]),
        ("decimal", &["Decimal"][..]),
        ("typing", &["ClassVar", "TypeAlias"][..]),
        ("uuid", &["UUID"][..]),
    ] {
        let mut plain = Vec::new();
        let mut lines = Vec::new();
        for name in group {
            let marked = format!("{IMPORTED}{name}");
            if !body.contains(&marked) {
                continue;
            }

            let mut own = (*name).to_owned();
            while taken.contains(own.as_str()) {
                own.insert(0, '_');
            }
            if own == *name {
                plain.push(*name);
            } else {
                lines.push(format!("{name} as {own}"));
            }
            body = body.replace(&marked, &own);
        }

        if !plain.is_empty() {
            lines.push(plain.join(", "));
        }
        lines.sort();
        for line in lines {
            head += &format!("from {module} import {line}\n");
        }
    }

    if body.is_empty() {
        head
    } else {
        format!("{head}\n{body}")
    }
}

/// Joins module-level declarations, grouping consecutive function signatures.
pub(super) fn declarations(parts: Vec<String>) -> String {
    let mut text = String::new();
    let mut after_class = false;
    for part in parts {
        let class = part.starts_with("class ");
        if !text.is_empty() && (after_class || class || !text.ends_with(": ...\n")) {
            text.push('\n');
        }
        after_class = class;
        text += &part;
    }
    text
}

/// A function signature and its optional docstring, keeping each argument whole.
pub(super) fn signature(
    deep: usize,
    name: &str,
    params: Vec<String>,
    result: &str,
    doc: &str,
) -> String {
    let indent = "    ".repeat(deep);
    let start = format!("{indent}def {name}(");
    let body = if doc.is_empty() { " ...\n".to_owned() } else { format!("\n{doc}") };
    let end = format!(") -> {result}:");
    let single = format!("{start}{}{end}", params.join(", "));
    let width = single.chars().count() + if doc.is_empty() { 4 } else { 0 };
    if width <= WIDTH || params.is_empty() {
        return single + &body;
    }

    let mut lines = format!("{start}\n");
    for param in params {
        lines += &format!("{indent}    {param},\n");
    }
    format!("{lines}{indent}{end}{body}")
}

/// A tuple of field names, with a trailing comma only in a singleton or multiline tuple.
pub(super) fn match_args(fields: &[String]) -> String {
    let mut names = fields.join(", ");
    if fields.len() == 1 {
        names.push(',');
    }
    let prefix = "        __match_args__ = (";
    if prefix.len() + names.chars().count() < WIDTH {
        return format!("{prefix}{names})\n");
    }
    format!("{prefix}\n            {},\n        )\n", fields.join(",\n            "))
}
