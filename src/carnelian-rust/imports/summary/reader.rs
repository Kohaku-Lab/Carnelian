//! From the text of an API to the API.

use std::collections::BTreeMap;
use std::str::SplitWhitespace;

use crate::imports::{
    Api, Callable, Closure, Impl, Item, Open, Receiver, RustType, Shape, Signature,
};

/// The API that a text is for. It comes from `write`, so a line in another form is left out.
pub fn read(text: &str) -> Api {
    let mut api = Api::default();
    let mut last = String::new();
    for line in text.lines() {
        // What is indented nowhere belongs to the type or the trait before it.
        let _ = read_line(&mut api, &mut last, line);
    }

    let own: Vec<String> = api.items.keys().cloned().collect();
    for path in own {
        api.known_as.entry(path.clone()).or_insert(path);
    }
    api
}

/// How many lifetimes a type declares.
fn lifetimes(word: &str) -> Option<usize> {
    match word {
        "owns" => Some(0),
        "borrows" => Some(1),
        count => count.parse().ok(),
    }
}

/// Reads one line. `last` is the type or the trait that functions belong to.
fn read_line(api: &mut Api, last: &mut String, line: &str) -> Option<()> {
    let mut words = line.split_whitespace();
    let (kind, name) = (words.next()?, words.next()?.to_owned());

    match kind {
        "path" => drop(api.known_as.insert(name, words.next()?.to_owned())),
        "derive" => drop(api.derives.insert(name, words.next()?.to_owned())),
        "type" => {
            let one = read_type(name.clone(), words)?;
            last.clone_from(&name);
            api.items.insert(name, Item::Type(one));
        }

        "form" => {
            let Some(Item::Type(of)) = api.items.get_mut(last) else { return None };
            let args = many(&mut words, shape)?;
            of.forms.entry(name).or_default().push((args, signature(&mut words)?));
        }

        "must" | "tuple" | "field" | "associated" | "variant" => {
            member(api, last, kind, name, &mut words)?
        }
        "unavailable" => {
            let Some(Item::Type(of)) = api.items.get_mut(last) else { return None };
            of.unavailable.insert(name, rest(words));
        }

        "textfn" => {
            let Some(Item::Trait(one)) = api.items.get_mut(last) else { return None };
            one.text.insert(name, signature(&mut words)?);
        }
        "trait" | "texttrait" => {
            last.clone_from(&name);
            api.items.insert(name, Item::Trait(contract(words, kind == "texttrait")?));
        }
        "const" => drop(api.items.insert(name, Item::Constant(shape(&mut words)?))),
        "alias" => drop(api.items.insert(name, Item::Alias(shape(&mut words)?))),

        "other" => drop(api.items.insert(name, Item::Other(rest(words)))),
        "fn" => belongs(api, last, name, Ok(signature(&mut words)?)),
        "no" => belongs(api, last, name, Err(rest(words))),

        "impl" => {
            let (target, open) = (shape(&mut words)?, open(&mut words)?);
            let item = if words.next()? == "+" { Some(shape(&mut words)?) } else { None };
            let associated = associations(&mut words)?;
            api.impls.push(Impl { of: name, target, open, item, associated });
        }
        _ => {}
    }
    Some(())
}

/// The type and its parameters before reading any members.
fn read_type(path: String, mut words: SplitWhitespace) -> Option<RustType> {
    let lifetimes = lifetimes(words.next()?)?;
    let open = many(&mut words, |words| words.next().map(str::to_owned))?;
    let mut ty = RustType { path, open, lifetimes, ..RustType::default() };
    for flag in words {
        ty.non_exhaustive |= flag == "more";
        ty.has_defaults |= flag == "defaults";
        if let Some(n) = flag.strip_prefix("units=") {
            ty.unit_defaults = n.parse().ok()?;
        }
        ty.is_unit |= flag == "unit";
    }
    Some(ty)
}

/// One field, associated constant or variant of the preceding type.
fn member(
    api: &mut Api,
    last: &str,
    kind: &str,
    name: String,
    words: &mut SplitWhitespace,
) -> Option<()> {
    let Some(Item::Type(of)) = api.items.get_mut(last) else { return None };
    if kind == "must" {
        of.must_use = Some(rest(words.clone()));
        return Some(());
    }

    if kind == "tuple" {
        of.tuple = Some(Box::new(signature(words)?));
    } else if kind == "variant" {
        let data = of.data.get_or_insert_with(|| crate::imports::Data::Variants(vec![]));
        let crate::imports::Data::Variants(variants) = data else { return None };
        let parts = many(words, |w| Some((w.next()?.to_owned(), shape(w)?)))?;
        variants.push((name, parts));
    } else {
        let map = if kind == "field" { &mut of.fields } else { &mut of.constants };
        map.insert(name, shape(words)?);
    }

    Some(())
}

/// What the trait requires from an implementation.
fn contract(mut words: SplitWhitespace, on_text: bool) -> Option<crate::imports::RustTrait> {
    let mut one = crate::imports::RustTrait { on_text, ..Default::default() };
    match words.next()? {
        "needs" => one.required = words.map(str::to_owned).collect(),
        "blocked" => one.blocked = Some(rest(words)),
        _ => return None,
    }
    Some(one)
}

/// Puts a function where it belongs. One with a path stands alone.
fn belongs(api: &mut Api, last: &str, name: String, one: Callable) {
    if name.contains("::") {
        api.items.insert(name, Item::Function(one));
        return;
    }
    match api.items.get_mut(last) {
        Some(Item::Type(of)) => drop(of.functions.insert(name, one)),
        Some(Item::Trait(of)) => drop(of.functions.insert(name, one)),
        _ => {}
    }
}

/// The words that are left.
fn rest(words: SplitWhitespace) -> String {
    words.collect::<Vec<&str>>().join(" ")
}

/// A number, and then as many things.
fn many<T>(
    words: &mut SplitWhitespace,
    mut one: impl FnMut(&mut SplitWhitespace) -> Option<T>,
) -> Option<Vec<T>> {
    let count: usize = words.next()?.parse().ok()?;
    (0..count).map(|_| one(words)).collect()
}

/// The associated types on an implementation.
fn associations(words: &mut SplitWhitespace) -> Option<BTreeMap<String, Shape>> {
    let mut found = BTreeMap::new();
    while let Some(name) = words.next() {
        found.insert(name.to_owned(), shape(words)?);
    }
    Some(found)
}

/// The open types, each with its traits.
fn open(words: &mut SplitWhitespace) -> Option<Vec<Open>> {
    many(words, |words| {
        let name = words.next()?.to_owned();
        let traits = many(words, |words| words.next().map(str::to_owned))?;
        let mut equalities = Vec::new();

        while words.clone().next() == Some("=") {
            words.next();
            let owner = words.next()?.to_owned();
            let name = words.next()?.to_owned();
            let shape = shape(words)?;
            equalities.push(crate::imports::Equality { owner, name, shape });
        }
        Some(Open { name, traits, equalities })
    })
}

/// What a function takes and gives.
fn signature(words: &mut SplitWhitespace) -> Option<Signature> {
    let word = words.next()?;
    let is_async = word == "async";
    let receiver = match if is_async { words.next()? } else { word } {
        "looks" => Some(Receiver::Looks),
        "changes" => Some(Receiver::Changes),
        "uses" => Some(Receiver::UsesUp),
        _ => None,
    };

    let generics = many(words, |words| words.next().map(str::to_owned))?;
    let open = open(words)?;
    let params = many(words, |words| Some((words.next()?.to_owned(), shape(words)?)))?;
    let gives = shape(words)?;
    let raises = path(words)?;
    let error_args = if words.clone().next() == Some("with") {
        words.next();
        many(words, shape)?
    } else {
        Vec::new()
    };

    let lends = many(words, |words| words.next()?.parse().ok())?;
    let lends_itself = words.next()? == "lends";
    let exits = words.clone().next() == Some("exits") && words.next().is_some();
    let must_use = (words.next() == Some("must")).then(|| rest(words.clone()));

    Some(Signature {
        is_async,
        must_use,
        receiver,
        generics,
        open,
        params,

        gives,
        raises,
        error_args,
        lends,
        lends_itself,
        exits,
    })
}

/// A path, or nothing for `-`.
fn path(words: &mut SplitWhitespace) -> Option<Option<String>> {
    let word = words.next()?;
    Some((word != "-").then(|| word.to_owned()))
}

/// A shape: a word, and what belongs to it.
fn shape(words: &mut SplitWhitespace) -> Option<Shape> {
    let name = |words: &mut SplitWhitespace| words.next().map(str::to_owned);
    Some(match words.next()? {
        "()" => Shape::Nothing,
        "bool" => Shape::Bool,
        "f64" => Shape::Float,
        "f32" => Shape::SmallFloat,
        "char" => Shape::Char,
        "&str" => Shape::Text,

        "String" => Shape::OwnText,
        "text" => Shape::EitherText,
        "&bytes" => Shape::Bytes,
        "mutbytes" => Shape::MutBytes,

        "textmap" => Shape::TextMap,
        "bytes" => Shape::OwnBytes,
        "cow-bytes" => Shape::EitherBytes,
        "buffer" => Shape::Buffer,
        word @ ("array" | "&array") => {
            Shape::Array { len: words.next()?.parse().ok()?, borrowed: word == "&array" }
        }
        "&path" => Shape::Path,
        "int" => Shape::Int(name(words)?),

        "items" => Shape::Items(Box::new(shape(words)?)),
        "list" => Shape::List(Box::new(shape(words)?)),
        "maybe" => Shape::Maybe(Box::new(shape(words)?)),
        "iterator" => Shape::Iterator(Box::new(shape(words)?)),
        "may" => {
            let error = name(words)?;
            Shape::Fallible(Box::new(shape(words)?), error)
        }
        "tuple" => Shape::Tuple(many(words, shape)?),
        "type" => Shape::Type(name(words)?, many(words, shape)?),
        "ref" => Shape::TypeRef(name(words)?, many(words, shape)?),
        "mut" => Shape::TypeMut(name(words)?, many(words, shape)?),

        "open" => Shape::Open(name(words)?),
        "openref" => Shape::OpenRef(name(words)?),
        "openmut" => Shape::OpenMut(name(words)?),
        "seen" => Shape::Seen(Box::new(shape(words)?)),
        "handler" => Shape::Handler(Box::new(shape(words)?), Box::new(shape(words)?)),
        word => {
            let bounds = super::callbacks::read(word)?;
            let (takes, gives) = (many(words, shape)?, shape(words)?);
            Shape::Function(Box::new(Closure { bounds, takes, gives, raises: path(words)? }))
        }
    })
}
