//! The methods of a class, as the macros of a family take them.

use crate::backend::rust::declarations::functions::head;
use crate::backend::rust::text::Rust;
use crate::form::rust::{Asked, Family, Function, Struct};
use crate::source::Span;

/// Lines in braces, with what stands before these: nothing for the methods of the class itself.
pub type Block = (String, Vec<(String, Span)>);

/// What the handle of an open class asks of those above it.
pub fn asked(one: &Struct) -> Vec<Block> {
    let above = one.families.iter().skip(1).flat_map(|family| {
        let own = family.methods.iter().filter(|one| one.of.is_none() && one.in_class.is_none());
        let own = own.map(|method| (method, listed_as(&method.function, true))).collect();
        let mut blocks = sorted(own);
        blocks[0].0 = format!("from {}", family.kind);
        blocks
    });
    above
        .filter(|(before, lines)| before != "async" && !lines.is_empty() || before == "async")
        .collect()
}

/// The traits that a class has because of one above it, for its handle.
pub fn from_above(out: &mut Rust, one: &Struct) {
    let origin = Some(one.span);
    for family in one.families.iter().skip(1) {
        for of in traits(family) {
            let path = of.strip_prefix("::").unwrap_or(of);
            out.line(0, &format!("\nimpl {path} for {} {{", one.name), origin);
            for method in family.methods.iter().filter(|method| method.of.as_ref() == Some(of)) {
                passed_on(out, family, &method.function);
            }
            out.line(0, "}", origin);
        }
    }
}

/// Writes a method that asks the object as one of the class above.
fn passed_on(out: &mut Rust, family: &Family, function: &Function) {
    let names = function.params.iter().map(|param| param.name.as_str());
    let args: Vec<_> = std::iter::once("crn::kin::ask(self)").chain(names).collect();
    let wait = if function.is_async { ".await" } else { "" };
    let call = format!("{}::{}({}){wait}", family.kind, function.name, args.join(", "));

    let first = Function { public: false, ..function.clone() };
    out.line(1, &format!("{} {{", head(&first)), Some(function.span));
    out.line(2, &call, Some(function.span));
    out.line(1, "}", Some(function.span));
}

/// The traits to which methods of a class belong.
fn traits(family: &Family) -> Vec<&String> {
    let mut all: Vec<_> = family.methods.iter().filter_map(|one| one.of.as_ref()).collect();
    all.dedup();
    all
}

/// What an object of a class answers for the one that `family` is about, which may be itself.
pub fn blocks(one: &Struct, family: &Family) -> Vec<Block> {
    let is_itself = family.path.is_empty();
    let line = |method: &Asked| {
        let head = listed_as(&method.function, is_itself && method.of.is_none());
        let Some(in_class) = &method.in_class else { return head };
        let value = as_asked(one, &method.function, format!("{}::{in_class}", one.name));
        format!("{head} = {value}")
    };

    let own = family.methods.iter().filter(|method| method.of.is_none());
    let mut blocks = sorted(own.map(|method| (method, line(method))).collect());

    for of in traits(family) {
        let of_it = |waits: bool| {
            let all = family.methods.iter().filter(move |method| method.of.as_ref() == Some(of));
            let all = all.filter(move |method| method.function.is_async == waits);
            all.map(|method| (line(method), method.function.span)).collect::<Vec<_>>()
        };
        let path = of.strip_prefix("::").unwrap_or(of);
        blocks.extend(for_trait(path, of_it(false), of_it(true)));
    }
    blocks
}

/// The methods of the class itself, and those of them that wait.
fn sorted(all: Vec<(&Asked, String)>) -> Vec<Block> {
    let of = |waits: bool| {
        let all = all.iter().filter(move |(method, _)| method.function.is_async == waits);
        all.map(|(method, line)| (line.clone(), method.function.span)).collect::<Vec<_>>()
    };
    let mut blocks = vec![(String::new(), of(false))];
    blocks.extend(Some(("async".to_owned(), of(true))).filter(|(_, lines)| !lines.is_empty()));
    blocks
}

/// The same for the methods of a trait.
fn for_trait(path: &str, now: Vec<(String, Span)>, later: Vec<(String, Span)>) -> Vec<Block> {
    let mut blocks = vec![(format!("for {path}"), now)];
    blocks.extend(Some((format!("async for {path}"), later)).filter(|(_, all)| !all.is_empty()));
    blocks
}

/// The first line of a method, with a name for how long it borrows if somebody waits for it.
fn listed_as(method: &Function, is_shown: bool) -> String {
    let mut one = method.clone();
    one.public &= is_shown;
    one.params.iter_mut().for_each(|param| param.mutable = false);
    if one.is_async {
        one.is_async = false;
        one.generics = "<'a>".to_owned();
        one.params.iter_mut().for_each(|param| param.ty = param.ty.replace('&', "&'a "));
        one.gives.get_or_insert_with(|| "()".to_owned());
    }
    head(&one)
}

/// Writes what stands before the first braces, and all of them.
pub fn listed(out: &mut Rust, first: &str, blocks: &[Block], origin: Option<Span>) {
    for (at, (before, lines)) in blocks.iter().enumerate() {
        let before = if at == 0 { first } else { before };
        if lines.is_empty() {
            out.line(1, &format!("{before} {{}}"), origin);
            continue;
        }

        out.line(1, &format!("{before} {{"), origin);
        lines.iter().for_each(|(line, span)| out.line(2, &format!("{line};"), Some(*span)));
        out.line(1, "}", origin);
    }
}

/// What a method of the class gives, as the class above says it. It may give an object of its own class.
fn as_asked(one: &Struct, function: &Function, call: String) -> String {
    let call = if function.is_async { format!("{call}.await") } else { call };
    let gives = function.gives.as_deref().unwrap_or_default();
    let is_handle = |ty: &str| one.families.iter().any(|family| family.handle == ty);

    let (inner, is_result) =
        match gives.strip_prefix("Result<").and_then(|all| all.rsplit_once(", ")) {
            Some((inner, _)) => (inner, true),
            None => (gives, false),
        };
    let inside = inner.strip_prefix("Option<").and_then(|all| all.strip_suffix('>'));
    let change = match inside {
        Some(inside) if is_handle(inside) => "|one| one.map(Into::into)",
        None if is_handle(inner) => "Into::into",
        _ => return call,
    };

    match (is_result, inside) {
        (true, _) => format!("{call}.map({change})"),
        (false, Some(_)) => format!("{call}.map(Into::into)"),
        (false, None) => format!("{call}.into()"),
    }
}
