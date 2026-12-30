//! Conditional `Unpin` implementations generated for pinned struct fields.

use crate::imports::rustdoc::aliases::types_of;
use crate::imports::rustdoc::docs::Doc;
use crate::imports::rustdoc::open::Scope;
use crate::imports::Json;

/// The bounds for a projected struct when every field can move, even those not pinned.
pub fn projected(doc: Doc, rule: &Json, path: &str) -> Option<Scope> {
    if path != "std::marker::Unpin" {
        return None;
    }
    let generics = rule.get("generics");
    let [predicate] = generics.get("where_predicates").items() else { return None };
    let bound = predicate.get("bound_predicate");
    let [one] = bound.get("bounds").items() else { return None };
    let of = one.get("trait_bound").get("trait");
    if doc.path(of.get("id"))? != path || *of.get("args") != Json::Null {
        return None;
    }

    let projection = bound.get("type").get("resolved_path");
    let owner = rule.get("for").get("resolved_path");
    let origin = types_of(projection).first()?.get("resolved_path");
    if doc.written_at(projection.get("id"))? != "pin_project_lite::__private::PinnedFieldsOf"
        || origin.get("path").text() != "__Origin"
        || types_of(origin) != types_of(owner)
    {
        return None;
    }

    let Json::Object(mut params) = generics.clone() else { return None };
    params.remove("where_predicates");
    let mut scope = Scope::default();
    scope.read(doc, &Json::Object(params)).ok()?;
    let (doc, item) = doc.item(owner.get("id"))?;
    let fields = item.get("inner").get("struct").get("kind").get("plain");
    let Json::List(ids) = fields.get("fields") else { return None };
    if fields.get("has_stripped_fields").is_true() || ids.is_empty() {
        return None;
    }

    for id in ids {
        let (doc, field) = doc.item(id)?;
        let ty = field.get("inner").get("struct_field");
        if let Json::Text(name) = ty.get("generic") {
            let param = scope.open.iter_mut().find(|p| p.name == *name)?;
            param.traits.push(path.to_owned());
        } else if !movable(doc, ty, path) {
            return None;
        }
    }
    Some(scope)
}

/// Whether a concrete field is movable without assuming anything about other types.
fn movable(doc: Doc, ty: &Json, path: &str) -> bool {
    if matches!(ty.only().0, "primitive" | "borrowed_ref") {
        return true;
    }
    let named = ty.get("resolved_path");
    let id = named.get("id");
    if doc.written_at(id).as_deref() == Some("alloc::boxed::Box") && types_of(named).len() == 1 {
        return true;
    }
    let Some((doc, item)) = doc.item(id) else { return false };
    let ids = item.get("inner").only().1.get("impls").items();

    ids.iter().filter_map(|id| doc.item(id)).any(|(doc, item)| {
        let rule = item.get("inner").get("impl");
        let generics = rule.get("generics");
        doc.path(rule.get("trait").get("id")).as_deref() == Some(path)
            && !rule.get("is_negative").is_true()
            && rule.get("for") == ty
            && generics.get("params").items().is_empty()
            && generics.get("where_predicates").items().is_empty()
    })
}
