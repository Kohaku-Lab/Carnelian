//! From an API to its text. Each line begins with a word that says what it is.

use crate::imports::{Api, Bounds, CallKind, Callable, Item, Open, Receiver, Shape, Signature};

/// A field or an associated constant of the preceding type.
fn member(kind: &str, name: &str, ty: &Shape) -> String {
    format!("{kind} {name} {}", shape(ty))
}

/// The whole text.
pub fn write(api: &Api) -> String {
    let mut lines = Vec::new();
    for (written, path) in api
        .known_as
        .iter()
        .filter(|(written, path)| written != path || !api.items.contains_key(*path))
    {
        lines.push(format!("path {written} {path}"));
    }

    for (path, origin) in &api.derives {
        lines.push(format!("derive {path} {origin}"));
    }

    for (path, item) in &api.items {
        match item {
            Item::Type(one) => {
                rust_type(&mut lines, path, one);
            }

            Item::Trait(one) => {
                let rule = match &one.blocked {
                    Some(why) => format!("blocked {why}"),
                    None => format!("needs {}", one.required.join(" ")),
                };
                let kind = if one.on_text { "texttrait" } else { "trait" };
                lines.push(format!("{kind} {path} {rule}"));

                for (name, sig) in &one.text {
                    lines.push(format!("textfn {name} {}", written(sig)));
                }
                lines.extend(one.functions.iter().map(|(name, one)| function(name, one)));
            }

            Item::Function(one) => lines.push(function(path, one)),
            Item::Constant(one) => lines.push(format!("const {path} {}", shape(one))),
            Item::Alias(one) => lines.push(format!("alias {path} {}", shape(one))),
            Item::Other(what) => lines.push(format!("other {path} {what}")),
        }
    }

    for one in &api.impls {
        let item = one.item.as_ref().map_or("-".to_owned(), |item| format!("+ {}", shape(item)));
        let mut line = format!("impl {} {} {} {item}", one.of, shape(&one.target), open(&one.open));
        for (name, ty) in &one.associated {
            line.push_str(&format!(" {name} {}", shape(ty)));
        }
        lines.push(line);
    }
    lines.iter().map(|line| format!("{}\n", line.trim_end())).collect()
}

/// The type and the variants exposed to a pattern.
fn type_head(lines: &mut Vec<String>, path: &str, one: &crate::imports::RustType) {
    let borrows = lifetimes(one.lifetimes);
    let more = if one.non_exhaustive { " more" } else { "" };
    let defaults = if one.has_defaults { " defaults" } else { "" };
    let unit = if one.is_unit { " unit" } else { "" };
    let mut header = format!("type {path} {borrows} {}{more}{defaults}{unit}", counted(&one.open));
    if one.unit_defaults != 0 {
        header.push_str(&format!(" units={}", one.unit_defaults));
    }
    lines.push(header);

    if let Some(reason) = &one.must_use {
        lines.push(format!("must {path} {reason}"));
    }
    for (name, why) in &one.unavailable {
        lines.push(format!("unavailable {name} {why}"));
    }
    if let Some(crate::imports::Data::Variants(variants)) = &one.data {
        for (name, parts) in variants {
            let fields = parts.iter().map(|(field, ty)| format!("{field} {}", shape(ty)));
            lines.push(format!("variant {name} {}", counted(&fields.collect::<Vec<_>>())));
        }
    }
}

/// A type with its fields, constants and functions.
fn rust_type(lines: &mut Vec<String>, path: &str, one: &crate::imports::RustType) {
    type_head(lines, path, one);
    if let Some(constructor) = &one.tuple {
        lines.push(format!("tuple {path} {}", written(constructor)));
    }
    lines.extend(one.fields.iter().map(|(n, ty)| member("field", n, ty)));
    lines.extend(one.constants.iter().map(|(n, ty)| member("associated", n, ty)));
    lines.extend(one.functions.iter().map(|(name, one)| function(name, one)));

    for (name, forms) in &one.forms {
        for (args, sig) in forms {
            let args = counted(&args.iter().map(shape).collect::<Vec<_>>());
            lines.push(format!("form {name} {args} {}", written(sig)));
        }
    }
}

/// How many there are, and each of them.
fn counted(all: &[String]) -> String {
    [&[all.len().to_string()], all].concat().join(" ")
}

/// A function, or why nobody can call it.
fn function(name: &str, one: &Callable) -> String {
    match one {
        Ok(signature) => format!("fn {name} {}", written(signature)),
        Err(why) => format!("no {name} {why}"),
    }
}

/// What a function takes and gives.
fn written(one: &Signature) -> String {
    let receiver = match one.receiver {
        None => "none",
        Some(Receiver::Looks) => "looks",
        Some(Receiver::Changes) => "changes",
        Some(Receiver::UsesUp) => "uses",
    };

    let params: Vec<String> =
        one.params.iter().map(|(name, ty)| format!("{name} {}", shape(ty))).collect();
    let lends: Vec<String> = one.lends.iter().map(ToString::to_string).collect();

    let mut failure = one.raises.clone().unwrap_or("-".to_owned());
    if !one.error_args.is_empty() {
        let args: Vec<_> = one.error_args.iter().map(shape).collect();
        failure.push_str(&format!(" with {}", counted(&args)));
    }

    let parts = [
        if one.is_async { format!("async {receiver}") } else { receiver.to_owned() },
        counted(&one.generics),
        open(&one.open),
        counted(&params),
        shape(&one.gives),
        failure,
        counted(&lends),
        if one.lends_itself { "lends".to_owned() } else { "-".to_owned() },
    ];

    let mut result = parts.join(" ");
    if one.exits {
        result.push_str(" exits");
    }
    if let Some(reason) = &one.must_use {
        result.push_str(&format!(" must {reason}"));
    }
    result
}

/// The lifetime parameters before the type parameters.
fn lifetimes(count: usize) -> String {
    match count {
        0 => "owns".to_owned(),
        1 => "borrows".to_owned(),
        n => n.to_string(),
    }
}

/// The open types, each with its traits.
fn open(all: &[Open]) -> String {
    let all: Vec<String> = all
        .iter()
        .map(|one| {
            let mut text = format!("{} {}", one.name, counted(&one.traits));
            for item in &one.equalities {
                text.push_str(&format!(" = {} {} {}", item.owner, item.name, shape(&item.shape)));
            }
            text
        })
        .collect();
    counted(&all)
}

/// The callback trait followed by lifetime and thread requirements.
fn callback(bounds: Bounds) -> String {
    let kind = match bounds.kind {
        CallKind::Fn => "fn",
        CallKind::FnMut => "fnmut",
        CallKind::FnOnce => "fnonce",
    };
    let mut parts = vec![kind];
    parts.extend(bounds.is_static.then_some("static"));
    parts.extend(bounds.send.then_some("send"));
    parts.extend(bounds.sync.then_some("sync"));
    parts.join("+")
}

/// A shape: a word, and what belongs to it.
fn shape(one: &Shape) -> String {
    let word = |word: &str, inner: &Shape| format!("{word} {}", shape(inner));
    let many = |word: &str, all: &[Shape]| {
        let all: Vec<String> = all.iter().map(shape).collect();
        format!("{word} {}", counted(&all))
    };

    match one {
        Shape::Nothing => "()".to_owned(),
        Shape::Bool => "bool".to_owned(),
        Shape::Float => "f64".to_owned(),
        Shape::SmallFloat => "f32".to_owned(),
        Shape::Char => "char".to_owned(),
        Shape::Text => "&str".to_owned(),

        Shape::OwnText => "String".to_owned(),
        Shape::EitherText => "text".to_owned(),
        Shape::Bytes => "&bytes".to_owned(),
        Shape::OwnBytes => "bytes".to_owned(),
        Shape::EitherBytes => "cow-bytes".to_owned(),
        Shape::Buffer => "buffer".to_owned(),
        Shape::MutBytes => "mutbytes".to_owned(),
        Shape::TextMap => "textmap".to_owned(),
        Shape::Array { len, borrowed: true } => format!("&array {len}"),
        Shape::Array { len, borrowed: false } => format!("array {len}"),
        Shape::Path => "&path".to_owned(),
        Shape::Int(name) => format!("int {name}"),

        Shape::Items(item) => word("items", item),
        Shape::List(item) => word("list", item),
        Shape::Maybe(inner) => word("maybe", inner),
        Shape::Iterator(inner) => word("iterator", inner),
        Shape::Fallible(inner, error) => format!("may {error} {}", shape(inner)),
        Shape::Tuple(parts) => many("tuple", parts),
        Shape::Type(path, args) => many(&format!("type {path}"), args),
        Shape::TypeRef(path, args) => many(&format!("ref {path}"), args),
        Shape::TypeMut(path, args) => many(&format!("mut {path}"), args),

        Shape::Open(name) => format!("open {name}"),
        Shape::OpenRef(name) => format!("openref {name}"),
        Shape::OpenMut(name) => format!("openmut {name}"),
        Shape::Seen(inner) => word("seen", inner),
        Shape::Handler(t, s) => format!("handler {} {}", shape(t), shape(s)),
        Shape::Function(one) => {
            let raises = one.raises.as_deref().unwrap_or("-");
            format!("{} {} {raises}", many(&callback(one.bounds), &one.takes), shape(&one.gives))
        }
    }
}
