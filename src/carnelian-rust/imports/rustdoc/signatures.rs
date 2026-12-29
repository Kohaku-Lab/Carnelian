//! What functions take and give.

use crate::imports::rustdoc::aliases::{resolved, result, types_of, Parts};
use crate::imports::rustdoc::docs::{awaited, Doc};
use crate::imports::rustdoc::open::{view_bound, Scope, BYTE_LIKE};
use crate::imports::rustdoc::shapes::shape;
use crate::imports::{Json, Open, Receiver, Shape, Signature};

/// The block that a function stands in, with what its names mean.
pub struct Block<'a> {
    pub scope: Scope,
    pub generics: &'a Json,
    /// The names of the types that the type has a default for.
    pub defaults: Vec<String>,
}

/// Why nobody can call a function whose result changes something that the call does not name.
const A_PART: &str = "it gives a part of something to change, in a way that has no words here";

/// The signature of a function, or why the language cannot call it.
pub fn signature(doc: Doc, item: &Json, block: Option<&Block>) -> Result<Signature, String> {
    let inner = item.get("inner").get("function");
    can_be_called(item, inner.get("header"))?;

    // What its names mean.
    let mut scope = block.map(|block| block.scope.clone()).unwrap_or_default();
    scope.read(doc, inner.get("generics"))?;

    // What it takes.
    let sig = inner.get("sig");
    let mut inputs = sig.get("inputs").items().iter().map(Json::items).peekable();
    let itself = inputs.next_if(|one| one.first().is_some_and(|name| name.text() == "self"));
    let receiver = itself.map(|one| receiver(&one[1])).transpose()?;

    let inputs: Vec<&[Json]> = inputs.collect();
    let params =
        inputs.iter().map(|one| Ok((one[0].text().to_owned(), taken(doc, &one[1], &mut scope)?)));
    let params = params.collect::<Result<Vec<(String, Shape)>, String>>()?;

    // Rust takes no default where nothing says the type.
    let defaults = block.map(|block| block.defaults.as_slice()).unwrap_or_default();
    let is_told = |name: &String| inputs.iter().any(|one| says(&one[1], name));
    if receiver.is_none() && !defaults.iter().all(is_told) {
        return Err("nothing says which form of its type is meant".to_owned());
    }

    let (is_async, output) = awaited(doc, inner);
    let (value, gives, raises) = given(doc, &output, &scope)?;
    is_of_receiver(&gives, receiver)?;
    let around = [block.map(|one| one.generics), Some(inner.get("generics"))];
    let (lends, lends_itself) = lent(doc, &value, itself, &inputs, around);

    // A type that stands nowhere else is one that the call does not say.
    let generics = own_types(inner);
    let told = |name: &str| names(&gives, name) || params.iter().any(|(_, p)| names(p, name));
    let is_unsaid = |name: &String| {
        let free = matches!(scope.meaning(name), Ok(Shape::Open(of)) if of == *name);
        free && !told(name) && !scope.defines(name)
    };
    if generics.iter().any(is_unsaid) {
        return Err("it is for types that the call does not say".to_owned());
    }

    let open = needed(&scope, &params, &gives, block.is_some());
    Ok(Signature { is_async, receiver, generics, open, params, gives, raises, lends, lends_itself })
}

/// Checks that a part of something is one of what the function is called on.
fn is_of_receiver(gives: &Shape, receiver: Option<Receiver>) -> Result<(), String> {
    match gives.is_part() && receiver != Some(Receiver::Changes) {
        true => Err(A_PART.to_owned()),
        false => Ok(()),
    }
}

/// The names of the types in the brackets of a function.
fn own_types(function: &Json) -> Vec<String> {
    let own = function.get("generics").get("params").items().iter();
    let own = own.filter(|one| {
        let (kind, ty) = one.get("kind").only();
        kind == "type" && !ty.get("is_synthetic").is_true()
    });
    own.map(|one| one.get("name").text().to_owned()).collect()
}

/// The result as Rust and Carnelian see it, and the error it may raise.
fn given(doc: Doc, output: &Json, scope: &Scope) -> Result<(Json, Shape, Option<String>), String> {
    let (value, raises) = match result(doc, output) {
        Some(Parts::Named(value, error)) => (value, Some(error)),
        Some(Parts::Written(value, error)) => match shape(doc, &error, scope) {
            Ok(Shape::Type(path, _)) => (value, Some(path)),
            _ => return Err("it fails with an error that is no type of a crate".to_owned()),
        },
        None => (output.clone(), None),
    };

    let gives = shape(doc, &value, scope).map_err(|what| format!("it gives {what}"))?;
    if !gives.is_part() && gives.has(&Shape::is_part) {
        return Err(A_PART.to_owned());
    }

    if gives.has(&|one| matches!(one, Shape::Function(f) if f.bounds.send || f.bounds.sync || f.bounds.is_static)) {
        return Err("its return type contains the callback itself".to_owned());
    }

    let is_deep = |one: &Shape| one.parts().iter().any(|part| part.has(&|one| *one == Shape::Path));
    let whole = if let Shape::Maybe(whole) = &gives { whole } else { &gives };
    if is_deep(whole) || !is_simple(&gives) {
        return Err("it gives numbers of another size inside of something".to_owned());
    }
    Ok((value, gives, raises))
}

/// Checks that nothing in the first word of a function keeps a program from calling it.
fn can_be_called(item: &Json, header: &Json) -> Result<(), String> {
    let why = match () {
        () if header.get("is_unsafe").is_true() => "it is `unsafe`",
        () if *item.get("deprecation") != Json::Null => "its crate says that it is outdated",
        () => return Ok(()),
    };
    Err(why.to_owned())
}

/// The open types that a call has to choose. A name that stands nowhere could never be known.
fn needed(
    scope: &Scope,
    params: &[(String, Shape)],
    gives: &Shape,
    is_in_block: bool,
) -> Vec<crate::imports::Open> {
    let is_named =
        |name: &str| params.iter().any(|(_, one)| names(one, name)) || names(gives, name);
    let open = scope
        .open
        .iter()
        .filter(|one| is_in_block || is_named(&one.name) || scope.defines(&one.name));
    open.cloned().collect()
}

/// Whether an open type is in this one.
fn names(shape: &Shape, name: &str) -> bool {
    shape.has(&|one| matches!(one, Shape::Open(of) | Shape::OpenRef(of) if of == name))
}

/// Whether the open type `name` stands in one that rustdoc wrote.
fn says(ty: &Json, name: &str) -> bool {
    match ty {
        Json::Object(entries) => {
            ty.get("generic").text() == name || entries.iter().any(|(_, one)| says(one, name))
        }
        Json::List(items) => items.iter().any(|one| says(one, name)),
        _ => false,
    }
}

/// What a method does with its value.
fn receiver(ty: &Json) -> Result<Receiver, String> {
    let (kind, inner) = ty.only();
    match kind {
        "generic" if inner.text() == "Self" => Ok(Receiver::UsesUp),
        "borrowed_ref" if inner.get("lifetime").text() == "'static" => {
            Err("it is called on something that is there as long as the program".to_owned())
        }

        "borrowed_ref" if inner.get("type").get("generic").text() == "Self" => {
            match inner.get("is_mutable").is_true() {
                true => Ok(Receiver::Changes),
                false => Ok(Receiver::Looks),
            }
        }
        _ => Err("it is called on a value that something else holds".to_owned()),
    }
}

/// A parameter of this type, or why nothing can be given for it.
fn taken(doc: Doc, ty: &Json, scope: &mut Scope) -> Result<Shape, String> {
    if let [bound] = ty.get("impl_trait").items() {
        if view_bound(doc, bound) == Some(BYTE_LIKE) {
            let name = format!("#{}", scope.open.len());
            let traits = vec![BYTE_LIKE.to_owned()];
            scope.open.push(Open { name: name.clone(), traits, equalities: Vec::new() });
            return Ok(Shape::Open(name));
        }
    }

    let made = shape(doc, ty, scope).map_err(|what| format!("it takes {what}"))?;
    let mut lifetimes = Vec::new();
    lifetimes_in(ty, &mut lifetimes);

    if lifetimes.iter().any(|one| one == "'static") {
        return Err("it takes something that is there as long as the program".to_owned());
    }
    match made.has(&|one| matches!(one, Shape::Char | Shape::EitherText)) || !is_simple(&made) {
        true => Err("it takes something that the language keeps in another way".to_owned()),
        false => Ok(made),
    }
}

/// Whether nothing that Rust keeps in another way is deep inside of a value.
fn is_simple(shape: &Shape) -> bool {
    let is_other = |one: &Shape| {
        let is_kept = matches!(one, Shape::SmallFloat | Shape::Char | Shape::EitherText);
        is_kept || one.is_other_int() || matches!(one, Shape::Fallible(..))
    };
    match shape {
        Shape::Maybe(inner) => inner.parts().iter().all(|one| !one.has(&is_other)),
        Shape::Function(_) => true,
        shape => shape.parts().iter().all(|one| !one.has(&is_other)),
    }
}

/// Which parameters the result looks into, and whether it does so into the value of the method. A lifetime
/// without a name is that of `self`, or of all the others.
fn lent(
    doc: Doc,
    output: &Json,
    itself: Option<&[Json]>,
    inputs: &[&[Json]],
    generics: [Option<&Json>; 2],
) -> (Vec<usize>, bool) {
    if !may_look(doc, output) {
        return (Vec::new(), false);
    }

    let mut lifetimes = Vec::new();
    lifetimes_in(output, &mut lifetimes);
    let is_elided = lifetimes.is_empty() || lifetimes.iter().any(|one| one == "'_");
    outliving(generics.into_iter().flatten(), &mut lifetimes);

    let lends = |ty: &Json| is_lent(ty, &lifetimes, is_elided && itself.is_none());
    let found = (0..inputs.len()).filter(|at| lends(&inputs[*at][1]));
    let looks_up = itself.is_some_and(|one| one[1].only().0 != "generic");
    (found.collect(), looks_up && (is_elided || itself.is_some_and(|one| lends(&one[1]))))
}

/// Whether a value of this type can look into something: a reference, or a type with a lifetime, also where
/// nobody wrote that.
fn may_look(doc: Doc, ty: &Json) -> bool {
    let ty = resolved(doc, ty);
    let (kind, inner) = ty.only();
    match kind {
        "" | "primitive" | "generic" => false,
        "resolved_path" => {
            let args = types_of(inner);
            args.into_iter().any(|one| may_look(doc, one)) || doc.has_lifetime(inner.get("id"))
        }
        "tuple" => inner.items().iter().any(|one| may_look(doc, one)),
        _ => true,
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

/// Adds the lifetimes that last at least as long as one of these, because a result with the shorter one
/// may look into what has the longer.
fn outliving<'a>(generics: impl Iterator<Item = &'a Json>, lifetimes: &mut Vec<String>) {
    let mut longer: Vec<(&str, &str)> = Vec::new();
    for one in generics {
        for param in one.get("params").items() {
            let others = param.get("kind").get("lifetime").get("outlives").items();
            longer.extend(others.iter().map(|other| (param.get("name").text(), other.text())));
        }
        for rule in one.get("where_predicates").items() {
            let rule = rule.get("lifetime_predicate");
            let others = rule.get("outlives").items();
            longer.extend(others.iter().map(|other| (rule.get("lifetime").text(), other.text())));
        }
    }

    // One may last longer than another that does.
    for _ in 0..longer.len() {
        for (long, short) in &longer {
            let is_there = |name: &str| lifetimes.iter().any(|one| one == name);
            if is_there(short) && !is_there(long) {
                lifetimes.push((*long).to_owned());
            }
        }
    }
}

/// Whether a parameter of this type is what a result with these lifetimes looks into. With `is_elided`
/// it may be any that has a lifetime without a name.
fn is_lent(ty: &Json, lifetimes: &[String], is_elided: bool) -> bool {
    let mut own = Vec::new();
    lifetimes_in(ty, &mut own);
    own.iter().any(|one| match one.as_str() {
        "'_" => is_elided,
        name => lifetimes.iter().any(|one| one == name),
    })
}
