//! What functions take and give.

use crate::imports::api::Signature;
use crate::imports::public::Doc;
use crate::imports::shapes::{shape, Shape};
use crate::imports::Json;

/// The signature of a function, or why the language cannot call it. `me` is the path of the type that
/// it belongs to, with the block that it stands in.
pub fn signature(doc: &Doc, inner: &Json, me: Option<(&str, &Json)>) -> Result<Signature, String> {
    let (header, sig) = (inner.get("header"), inner.get("sig"));
    if header.get("is_unsafe").is_true() {
        return Err("it is `unsafe`".to_owned());
    }
    if header.get("is_async").is_true() {
        return Err("it is `async`".to_owned());
    }

    // What it takes.
    let path = me.map(|(path, _)| path);
    let mut inputs = sig.get("inputs").items().iter().map(Json::items).peekable();
    let itself = inputs.next_if(|one| one.first().is_some_and(|name| name.text() == "self"));
    if itself.is_some_and(|one| !is_read(&one[1])) {
        return Err("it changes or uses up the value it is called on".to_owned());
    }

    let inputs: Vec<&[Json]> = inputs.collect();
    let params = inputs.iter().map(|one| {
        let made = shape(doc, &one[1], path).map_err(|what| format!("it takes {what}"))?;
        if matches!(&made, Shape::Maybe(inner) if inner.is_other_int()) {
            return Err("it takes an `Option` of an int that is not `i64`".to_owned());
        }
        Ok((one[0].text().to_owned(), made))
    });
    let params = params.collect::<Result<Vec<(String, Shape)>, String>>()?;

    // What it gives.
    let output = sig.get("output");
    let (output, raises) = match result(output) {
        Some((ty, error)) => (ty, Some(error_of(doc, error)?)),
        None => (output, None),
    };
    let gives = shape(doc, output, path).map_err(|what| format!("it gives {what}"))?;

    let mut lifetimes = Vec::new();
    lifetimes_in(output, &mut lifetimes);
    let lends = |ty: &Json| is_lent(ty, &lifetimes);
    Ok(Signature {
        is_method: itself.is_some(),
        lends: (0..inputs.len()).filter(|at| lends(&inputs[*at][1])).collect(),
        lends_itself: itself.is_some_and(|one| lends(&one[1])) || is_elided(&lifetimes),
        params,
        gives,
        raises,
    })
}

/// Whether a method only looks at its value.
fn is_read(ty: &Json) -> bool {
    let (kind, inner) = ty.only();
    let is_itself = inner.get("type").get("generic").text() == "Self";
    kind == "borrowed_ref" && is_itself && !inner.get("is_mutable").is_true()
}

/// The two types of a `Result`.
fn result(output: &Json) -> Option<(&Json, &Json)> {
    let path = output.get("resolved_path");
    let name = path.get("path").text();
    if name.rsplit("::").next() != Some("Result") {
        return None;
    }

    match path.get("args").get("angle_bracketed").get("args").items() {
        [value, error] => Some((value.get("type"), error.get("type"))),
        _ => None,
    }
}

/// The path of the error in a `Result`.
fn error_of(doc: &Doc, ty: &Json) -> Result<String, String> {
    match shape(doc, ty, None) {
        Ok(Shape::Type(path)) => Ok(path),
        _ => Err("it fails with an error of another crate".to_owned()),
    }
}

/// Collects the lifetimes in a type. One without a name is `'_`.
fn lifetimes_in(ty: &Json, found: &mut Vec<String>) {
    for (name, inner) in ty.entries() {
        match (name, inner) {
            ("lifetime", Json::Text(lifetime)) => found.push(lifetime.clone()),
            ("lifetime", _) => found.push("'_".to_owned()),
            _ => lifetimes_in(inner, found),
        }
    }
    ty.items().iter().for_each(|inner| lifetimes_in(inner, found));
}

/// Whether a parameter of this type is what a result with these lifetimes looks into.
fn is_lent(ty: &Json, lifetimes: &[String]) -> bool {
    let mut own = Vec::new();
    lifetimes_in(ty, &mut own);
    own.iter().any(|one| one != "'_" && one != "'static" && lifetimes.contains(one))
}

/// Whether a result has a lifetime without a name, which is that of `self`.
fn is_elided(lifetimes: &[String]) -> bool {
    lifetimes.iter().any(|one| one == "'_")
}
