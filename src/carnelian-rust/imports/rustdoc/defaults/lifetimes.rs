//! Lifetime requirements that a local value cannot satisfy.

use crate::imports::rustdoc::docs::Doc;
use crate::imports::Json;

/// An implementation or associated type that is not known to accept an ordinary borrow.
pub(in crate::imports::rustdoc) fn needs_static(doc: Doc, value: &Json) -> bool {
    restricted(doc, value, 16)
}

/// Searches a type and the declarations of its aliases, with a bound on alias chains.
fn restricted(doc: Doc, value: &Json, depth: usize) -> bool {
    match value {
        Json::Text(name) => name == "'static",
        Json::List(values) => values.iter().any(|one| restricted(doc, one, depth)),
        Json::Object(fields) => {
            fields.get("resolved_path").is_some_and(|path| alias_bound(doc, path, depth))
                || fields.values().any(|one| restricted(doc, one, depth))
        }
        _ => false,
    }
}

/// A type alias that includes a static borrow or whose expansion is too deep to verify.
fn alias_bound(doc: Doc, path: &Json, depth: usize) -> bool {
    let Some((owner, item)) = doc.item(path.get("id")) else { return false };
    let ("type_alias", alias) = item.get("inner").only() else { return false };
    depth == 0 || restricted(owner, alias.get("type"), depth - 1)
}

/// A declared lifetime that must last for the whole program, inline or after `where`.
pub(super) fn requires_static(generics: &Json) -> bool {
    let inline = generics.get("params").items().iter().map(|p| p.get("kind").get("lifetime"));
    let clauses =
        generics.get("where_predicates").items().iter().map(|p| p.get("lifetime_predicate"));
    inline
        .chain(clauses)
        .any(|rule| rule.get("outlives").items().iter().any(|life| life.text() == "'static"))
}
