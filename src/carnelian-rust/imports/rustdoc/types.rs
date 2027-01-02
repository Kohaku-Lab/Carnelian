//! Types and traits of a crate, with their functions.

use std::collections::BTreeMap;

use crate::imports::rustdoc::aliases::{result, types_of, Parts};
use crate::imports::rustdoc::docs::{is_unstable, Doc};
use crate::imports::rustdoc::open::Scope;
use crate::imports::rustdoc::shapes::shape;
use crate::imports::rustdoc::signatures::{signature, Block};
use crate::imports::{Impl, Json, RustTrait, RustType, Shape};

/// The trait of what can be made of something else.
const FROM: &str = "std::convert::From";
/// Why a function of only some forms of a type cannot be called.
const ONE_FORM: &str = "it belongs to one form of a type that has several";

/// A struct or an enum, which `inner` describes. Notes the traits that it has.
pub fn rust_type(doc: Doc, path: &str, inner: &Json, impls: &mut Vec<Impl>) -> RustType {
    let params = inner.get("generics").get("params").items();
    let open =
        params.iter().filter(|p| p.get("kind").only().0 == "type" && super::shapes::required(p));

    let mut found = RustType {
        path: path.to_owned(),
        open: open.map(|one| one.get("name").text().to_owned()).collect(),
        has_defaults: params.iter().any(|p| !super::shapes::required(p)),
        unit_defaults: params.iter().filter(|p| super::shapes::defaults_to_unit(p)).count(),
        lifetimes: params.iter().filter(|p| p.get("kind").only().0 == "lifetime").count(),
        ..RustType::default()
    };

    found.fields = fields(doc, &found, inner);

    for id in inner.get("impls").items() {
        let Some((doc, item)) = doc.item(id).filter(|(_, item)| !is_unstable(item)) else {
            continue;
        };
        let one = item.get("inner").get("impl");
        if *one.get("trait") != Json::Null {
            impls.extend(rule(doc, one).map(|r| super::shapes::nominal_string(&found.path, r)));
            continue;
        }

        members(doc, &mut found, params, one);
    }
    found
}

/// Public functions and associated constants of a type.
pub(super) fn members(doc: Doc, found: &mut RustType, params: &[Json], one: &Json) {
    let block = block(doc, found, params, one);
    for id in one.get("items").items() {
        let public = doc.item(id).filter(|(_, item)| doc.shows(item));
        let Some((doc, item)) = public else { continue };
        let name = item.get("name").text().to_owned();
        let (kind, inner) = item.get("inner").only();

        if kind == "function" {
            let made = block.as_ref().map_err(Clone::clone);
            let mut made = made.and_then(|block| signature(doc, item, Some(block)));
            super::shapes::constructor(&found.path, &name, &mut made);
            if let (Ok(block), Ok(sig)) = (&block, &made) {
                remember_form(found, &name, block, sig);
            }

            if made.is_ok() || !found.functions.contains_key(&name) {
                found.functions.insert(name, made);
            }
        } else if kind == "assoc_const"
            && params.is_empty()
            && item.get("deprecation") == &Json::Null
        {
            let Ok(block) = &block else { continue };
            if let Ok(ty) = shape(doc, inner.get("type"), &block.scope) {
                found.constants.insert(name, ty);
            }
        }
    }
}

/// The receiver arguments of a method that is only available on one concrete type.
fn remember_form(found: &mut RustType, name: &str, block: &Block, sig: &crate::imports::Signature) {
    let Some(Shape::Type(_, args)) = &block.scope.me else { return };
    let concrete =
        !args.is_empty() && !args.iter().any(|a| a.has(&|part| matches!(part, Shape::Open(_))));
    if concrete {
        found.forms.entry(name.to_owned()).or_default().push((args.clone(), sig.clone()));
    }
}

/// The fields of a struct that a program can read.
fn fields(doc: Doc, of: &RustType, inner: &Json) -> BTreeMap<String, Shape> {
    let mut scope = Scope::default();
    of.open.iter().for_each(|name| scope.name(name, Shape::Open(name.clone())));

    let ids = inner.get("kind").get("plain").get("fields").items();
    let open = ids.iter().filter_map(|id| doc.item(id)).filter(|(_, item)| doc.shows(item));
    let known = open.filter_map(|(doc, item)| {
        let made = shape(doc, item.get("inner").get("struct_field"), &scope).ok()?;
        Some((item.get("name").text().to_owned(), made.lent()?))
    });
    known.collect()
}

/// The type used for an omitted trailing parameter.
fn default_of(param: &Json) -> &Json {
    param.get("kind").get("type").get("default")
}

/// What the names in a block of functions mean, which is for a type with these `params`.
fn block<'a>(doc: Doc, of: &RustType, params: &[Json], one: &'a Json) -> Result<Block<'a>, String> {
    let args = one.get("for").get("resolved_path").get("args").get("angle_bracketed");
    let mut scope = Scope::default();
    of.open.iter().for_each(|name| scope.name(name, Shape::Open(name.clone())));
    let mut fixed = BTreeMap::new();

    for (param, arg) in params.iter().zip(args.get("args").items()) {
        let name = param.get("name").text();
        let default = if super::shapes::required(param) { &Json::Null } else { default_of(param) };
        let given = arg.get("type");
        match given.get("generic").text() {
            _ if arg.get("lifetime").text() == "'static" => return Err(ONE_FORM.to_owned()),
            _ if *given == Json::Null => {}

            // What has a default is that. The program never hears of it.
            own if *default != Json::Null && !own.is_empty() => {
                // One that has no words here is a type that nobody can name.
                let unknown = Shape::Type(own.to_owned(), Vec::new());
                scope.name(own, shape(doc, default, &scope).unwrap_or(unknown));
            }

            "" if *default != Json::Null => {
                let form = |ty: &Json| shape(doc, ty, &Scope::default()).ok();
                if form(given).is_none() || form(given) != form(default) {
                    return Err(ONE_FORM.to_owned());
                }
            }

            "" => {
                let ty = shape(doc, given, &Scope::default()).map_err(|_| ONE_FORM.to_owned())?;
                fixed.insert(name.to_owned(), ty);
            }
            own => scope.name(own, Shape::Open(name.to_owned())),
        }
    }

    if !fixed.is_empty() && fixed.len() != of.open.len() {
        return Err(ONE_FORM.to_owned());
    }
    let args = of
        .open
        .iter()
        .map(|name| fixed.remove(name).unwrap_or_else(|| Shape::Open(name.clone())))
        .collect();
    scope.me = Some(Shape::Type(of.path.clone(), args));
    super::associated::read(&mut scope, doc, one.get("generics"))?;
    Ok(Block { scope, declaration: one })
}

/// A trait with its functions, of which `Self` is open.
pub fn rust_trait(doc: Doc, inner: &Json) -> RustTrait {
    let mut scope = Scope::default();
    scope.me = Some(Shape::Open("Self".to_owned()));
    let is_simple = scope.read(doc, inner.get("generics"));
    let block = Block { scope, declaration: inner };

    let mut found = RustTrait { blocked: blocked(inner), ..RustTrait::default() };
    for id in inner.get("items").items() {
        let Some((_, item)) = doc.item(id).filter(|(_, item)| !is_unstable(item)) else {
            continue;
        };
        let name = item.get("name").text().to_owned();
        let (kind, part) = item.get("inner").only();

        if kind == "function" {
            if !part.get("has_body").is_true() {
                found.required.push(name.clone());
            }
            let made = is_simple.clone().and_then(|()| signature(doc, item, Some(&block)));
            found.functions.insert(name, made);
        } else if found.blocked.is_none() && matches!(kind, "assoc_type" | "assoc_const") {
            found.blocked = Some(format!("it declares an associated item `{name}`"));
        }
    }

    if found.blocked.is_some() {
        found.required.clear();
    }
    found
}

/// What prevents writing an implementation independently of the method signatures.
fn blocked(inner: &Json) -> Option<String> {
    if inner.get("is_unsafe").is_true() || inner.get("is_auto").is_true() {
        return Some("it is not for you to implement".to_owned());
    }
    if !inner.get("generics").get("params").items().is_empty() {
        return Some("the trait needs type parameters".to_owned());
    }

    for bound in inner.get("bounds").items() {
        let name = bound.get("trait_bound").get("trait").get("path").text();
        if !matches!(name, "Sized" | "PointeeSized") {
            return Some(format!("it also requires `{name}`"));
        }
    }
    None
}

/// Notes which types have a trait of this crate.
pub fn impls_of_trait(doc: Doc, inner: &Json, impls: &mut Vec<Impl>) {
    for id in inner.get("implementations").items() {
        if let Some((doc, item)) = doc.item(id) {
            let one = item.get("inner").get("impl");
            match rule(doc, one) {
                Some(found) => impls.push(found),
                None => impls.extend(super::defaults::arithmetic(doc, one)),
            }
        }
    }
}

/// The rule that a block with a trait is, if the language can say it.
pub(super) fn rule(doc: Doc, one: &Json) -> Option<Impl> {
    let of = one.get("trait");
    let path = doc.path(of.get("id"))?;
    (!one.get("is_negative").is_true()).then_some(())?;

    let binary = Impl::binary(&path);
    let accepts = matches!(path.as_str(), FROM | "futures_sink::Sink" | "std::ops::Index");
    if !binary && !accepts && !super::defaults::ordinary_trait(doc, one, &path) {
        return super::associated::forwarded(doc, one, &path);
    }

    if *one.get("blanket_impl") != Json::Null {
        return super::associated::blanket(doc, one, path);
    }
    let Some(mut scope) = super::defaults::read_impl(doc, one, &path) else {
        return super::associated::forwarded(doc, one, &path);
    };
    let target = super::defaults::subject(doc, one, &mut scope)?;
    scope.me = Some(target.clone());
    let item = match path.as_str() {
        _ if accepts => Some(shape(doc, types_of(of).first()?, &scope).ok()?),
        _ if binary => Some(super::associated::operand(doc, of, &scope)?),
        "std::iter::Iterator" | "std::iter::IntoIterator" => item_of(doc, one, &scope, "Item"),
        "std::ops::Deref" => item_of(doc, one, &scope, "Target"),
        _ => None,
    };

    let inputs = |name: &str| {
        let has = |one: &Shape| matches!(one, Shape::Open(of) | Shape::OpenRef(of) if of == name);
        let input = binary || path == "std::ops::Index";
        target.has(&has) || (input && item.as_ref().is_some_and(|rhs| rhs.has(&has)))
    };
    let associated = super::defaults::definitions(doc, one, &scope, &path);
    let open = scope.open.iter().filter(|p| inputs(&p.name) || scope.defines(&p.name));
    let open = open.cloned().collect();
    Some(Impl { of: path, target, open, item, associated })
}

/// The type that a block calls `name`: what an iterator gives, or what a value stands for.
fn item_of(doc: Doc, one: &Json, scope: &Scope, name: &str) -> Option<Shape> {
    let items = one.get("items").items().iter().filter_map(|id| doc.item(id));
    let mut items = items.filter(|(_, item)| item.get("name").text() == name);
    let (doc, item) = items.next()?;
    let ty = item.get("inner").get("assoc_type").get("type");
    super::associated::deref_target(name, ty).or_else(|| item_shape(doc, ty, scope))
}

/// The item type declared on an opaque iterator result.
pub(super) fn iterator(doc: Doc, ty: &Json, scope: &Scope) -> Option<Shape> {
    for bound in ty.get("impl_trait").items() {
        let of = bound.get("trait_bound").get("trait");
        if doc.path(of.get("id")).as_deref() != Some("std::iter::Iterator") {
            continue;
        }
        let args = of.get("args").get("angle_bracketed");
        let item =
            args.get("constraints").items().iter().find(|c| c.get("name").text() == "Item")?;
        let ty = item.get("binding").get("equality").get("type");
        if ty != &Json::Null {
            return Some(Shape::Iterator(Box::new(item_shape(doc, ty, scope)?)));
        }
    }
    None
}

/// The successful value and optional error of one iterator item.
fn item_shape(doc: Doc, ty: &Json, scope: &Scope) -> Option<Shape> {
    let known = |ty: &Json| shape(doc, ty, scope).ok();
    match result(doc, ty) {
        Some(Parts::Named(value, error)) => Some(Shape::Fallible(Box::new(known(&value)?), error)),
        Some(Parts::Written(value, error)) => match known(&error)? {
            Shape::Type(path, _) => Some(Shape::Fallible(Box::new(known(&value)?), path)),
            _ => None,
        },
        None => known(ty),
    }
}
