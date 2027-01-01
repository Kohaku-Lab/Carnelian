//! What stands at the left edge of a file.

use crate::syntax::tree::{
    Class, Enum, Export, Function, Generic, Implement, Import, Item, MethodKind, Mode, Module,
    Origin, Param, Passing, Trait, TypeForm, TypeName,
};
use crate::syntax::writer::statements::block;
use crate::syntax::writer::values::{bare, quoted, value};

/// The text of a file.
pub fn write(module: &Module) -> String {
    let doc = module.doc.iter().map(|text| doc(text, 0));
    let imports: String = module.imports.iter().map(import).collect();
    let imports = (!imports.is_empty()).then_some(imports);

    let exports: String = module.exports.iter().map(export).collect();
    let exports = (!exports.is_empty()).then_some(exports);

    let first = doc.chain(imports).chain(exports);
    let items: Vec<String> = first.chain(module.items.iter().map(item)).collect();
    items.join("\n\n")
}

/// What says what a declaration is for, `deep` steps from the left edge.
fn doc(text: &str, deep: usize) -> String {
    let space = "    ".repeat(deep);
    let is_plain = |one: char| one == '\n' || !one.is_control() && one != '\\' && one != '"';

    // Three quotes, where nothing in it needs a backslash.
    if !text.chars().all(is_plain) {
        return format!("{space}{}\n", quoted(text));
    }
    let lines = text.lines().enumerate().map(|(at, line)| match at == 0 || line.is_empty() {
        true => line.to_owned(),
        false => format!("{space}{line}"),
    });

    let end = if text.contains('\n') { format!("\n{space}") } else { String::new() };
    format!("{space}\"\"\"{}{end}\"\"\"\n", lines.collect::<Vec<String>>().join("\n"))
}

/// `from path import names`, with its line end.
fn import(one: &Import) -> String {
    let path: Vec<&str> = one.path.iter().map(|name| name.text.as_str()).collect();
    let names = one.names.iter().map(|one| match &one.alias {
        Some(alias) => format!("{} as {}", one.name.text, alias.text),
        None => one.name.text.clone(),
    });

    let names = names.collect::<Vec<String>>().join(", ");
    let origin = match one.origin {
        Origin::Std => "std.".to_owned(),
        Origin::Rust => "rust.".to_owned(),
        Origin::Near(above) => ".".repeat(above + 1),
    };
    format!("from {origin}{} import {names}\n", path.join("."))
}

/// `export names to python`, with its line end.
fn export(one: &Export) -> String {
    let names: Vec<&str> = one.names.iter().map(|name| name.text.as_str()).collect();
    let option = match one.releases {
        Some(true) => "(release_gil=True)",
        Some(false) => "(release_gil=False)",
        None => "",
    };
    format!("export {} to python{option}\n", names.join(", "))
}

/// A declaration, with a line end behind its last line.
fn item(one: &Item) -> String {
    let derives = match one {
        Item::Class(one) => one.derives.as_slice(),
        Item::Enum(one) => one.derives.as_slice(),
        _ => &[],
    };
    let derives: Vec<&str> = derives.iter().map(|name| name.text.as_str()).collect();
    let above = match derives.is_empty() {
        true => String::new(),
        false => format!("@derive({})\n", derives.join(", ")),
    };

    let text = match one {
        Item::Class(one) => class(one),
        Item::Function(one) => function(one, 0),
        Item::Enum(one) => enumeration(one),
        Item::Trait(one) => contract(one),
        Item::Implement(one) => implement(one),
        Item::Const(one) => {
            let ty = one.ty.as_ref().map_or(String::new(), |ty| format!(": {}", type_name(ty)));
            let names = std::iter::once(&one.name).chain(&one.others);
            let names = names.map(|name| name.text.as_str()).collect::<Vec<_>>().join(", ");
            format!("{names}{ty} = {}\n", bare(&one.value))
        }

        Item::Alias(one) => {
            let distinct = if one.distinct { "distinct " } else { "" };
            format!("type {} = {distinct}{}\n", one.name.text, type_name(&one.ty))
        }
    };
    above + &text
}

/// A class with its fields and methods.
fn class(one: &Class) -> String {
    let bases: Vec<String> = one.bases.iter().map(type_name).collect();
    let bases = match bases.is_empty() {
        true => String::new(),
        false => format!("({})", bases.join(", ")),
    };

    let consts: String = one
        .consts
        .iter()
        .map(|one| format!("    {} = {}\n", one.name.text, bare(&one.value)))
        .collect();
    let fields: String = one.fields.iter().map(|field| format!("    {}\n", param(field))).collect();
    let methods: Vec<String> = one.methods.iter().map(|method| function(method, 1)).collect();
    let doc = one.doc.iter().map(|text| doc(text, 1)).collect();
    let parts = [doc, consts + &fields, methods.join("\n")];
    let parts: Vec<String> = parts.into_iter().filter(|part| !part.is_empty()).collect();

    let body = if parts.is_empty() { "    pass\n".to_owned() } else { parts.join("\n") };
    let word = if one.is_struct { "struct" } else { "class" };
    format!("{word} {}{}{bases}:\n{body}", one.name.text, generics(&one.generics))
}

/// A trait with the heads of what it needs, and the methods that it brings along.
fn contract(one: &Trait) -> String {
    let doc = one.doc.iter().map(|text| doc(text, 1)).collect();
    let needed =
        one.needed.iter().map(|m| format!("{}    {}\n", marker(m.method_kind, "    "), head(m)));

    let methods: Vec<String> = one.methods.iter().map(|method| function(method, 1)).collect();
    let parts = [doc, needed.collect::<String>(), methods.join("\n")];
    let parts: Vec<String> = parts.into_iter().filter(|part| !part.is_empty()).collect();
    format!("trait {}:\n{}", one.name.text, parts.join("\n"))
}

/// Methods for a type that is there already.
fn implement(one: &Implement) -> String {
    let contract =
        one.contract.as_ref().map_or(String::new(), |ty| format!("{} for ", type_name(ty)));

    let methods: Vec<String> = one.methods.iter().map(|method| function(method, 1)).collect();
    let body = if methods.is_empty() { "    pass\n".to_owned() } else { methods.join("\n") };
    format!("implement {contract}{}:\n{body}", type_name(&one.target))
}

/// `[name: bound and bound]`, or nothing.
fn generics(all: &[Generic]) -> String {
    let all = all.iter().map(|one| {
        let bounds: Vec<String> = one.bounds.iter().map(type_name).collect();
        match bounds.is_empty() {
            true => one.name.text.clone(),
            false => format!("{}: {}", one.name.text, bounds.join(" and ")),
        }
    });

    let all = all.collect::<Vec<String>>().join(", ");
    if all.is_empty() {
        return all;
    }
    format!("[{all}]")
}

/// An enum with its variants and methods.
fn enumeration(one: &Enum) -> String {
    let consts: String = one
        .consts
        .iter()
        .map(|one| format!("    {} = {}\n", one.name.text, bare(&one.value)))
        .collect();

    let variants = one.variants.iter().map(|variant| {
        let parts: Vec<String> = variant.parts.iter().map(param).collect();
        let parts =
            if parts.is_empty() { String::new() } else { format!("({})", parts.join(", ")) };
        format!("    {}{parts}\n", variant.name.text)
    });
    let methods: Vec<String> = one.methods.iter().map(|method| function(method, 1)).collect();
    let doc = one.doc.iter().map(|text| doc(text, 1)).collect();

    let parts = [doc, consts + &variants.collect::<String>(), methods.join("\n")];
    let parts: Vec<String> = parts.into_iter().filter(|part| !part.is_empty()).collect();
    format!("enum {}:\n{}", one.name.text, parts.join("\n"))
}

/// The marker above a method or trait declaration.
fn marker(kind: MethodKind, space: &str) -> String {
    kind.mark().map(|mark| format!("{space}{mark}\n")).unwrap_or_default()
}

/// A function with its body, `deep` steps from the left edge.
pub fn function(one: &Function, deep: usize) -> String {
    let space = "    ".repeat(deep);
    let mark = marker(one.method_kind, &space);
    let doc: String = one.doc.iter().map(|text| doc(text, deep + 1)).collect();
    let marks: String =
        one.decorators.iter().map(|name| format!("{space}@{}\n", name.text)).collect();
    format!("{mark}{marks}{space}{}:\n{doc}{}", head(one), block(&one.body, deep + 1))
}

/// The first line of a function, without its `:`.
pub fn head(one: &Function) -> String {
    let name = format!("{}{}", one.name.text, generics(&one.generics));
    let receiver = one.receiver.iter().map(|receiver| {
        let word = if receiver.is_cls { "cls" } else { "self" };
        format!("{}{word}", mode(receiver.mode))
    });

    let mut params: Vec<String> = receiver.collect();
    let mut named = false;
    for one in &one.params {
        if one.passing == Passing::Keyword && !named {
            params.push("*".to_owned());
        }
        named |= one.passing != Passing::Either;
        params.push(param(one));
    }

    let gives = match &one.gives {
        Some(ty) => format!(" -> {}", type_name(ty)),
        None => String::new(),
    };

    let errors: Vec<&str> = one.raises.iter().map(|error| error.text.as_str()).collect();
    let raises = match errors.is_empty() {
        true => String::new(),
        false => format!(" raise {}", errors.join(", ")),
    };

    let prefix = if one.is_async { "async " } else { "" };
    format!("{prefix}def {name}({}){gives}{raises}", params.join(", "))
}

/// The word before a parameter, with the space behind it.
fn mode(mode: Mode) -> &'static str {
    match mode {
        Mode::Mutable => "mutable ",
        // `own` stands before the type.
        Mode::Read | Mode::Take => "",
    }
}

/// `name: type = default`, with the word before it.
pub fn param(one: &Param) -> String {
    let default = one.default.as_ref().map_or(String::new(), |v| format!(" = {}", value(v, 0)));

    let ty = match one.ty.form {
        TypeForm::LeftOut => String::new(),
        _ => format!(": {}", type_name(&one.ty)),
    };
    format!("{}{}{}{ty}{default}", one.passing.prefix(), mode(one.mode), one.name.text)
}

/// A type with the types in its brackets.
pub fn type_name(one: &TypeName) -> String {
    let sep = if matches!(one.form, TypeForm::Union) { " | " } else { ", " };
    let args = one.args.iter().map(type_name).collect::<Vec<_>>().join(sep);
    let or_none = if one.or_none { " | None" } else { "" };
    let held = match (one.is_view, one.is_own) {
        (true, _) => "view ",
        (_, true) => "own ",
        _ => "",
    };

    let word = match &one.form {
        TypeForm::Iteration { yields: true, .. } => return format!("yield {args}"),
        TypeForm::Function { raises, grouped, .. }
        | TypeForm::Iteration { raises, grouped, .. } => {
            let mut text = match &one.form {
                TypeForm::Function { gives, .. } => {
                    let result =
                        gives.as_ref().map_or(String::new(), |r| format!(" -> {}", type_name(r)));
                    format!("({args}){result}")
                }
                _ => format!("{held}Iterator[{args}]"),
            };

            if !raises.is_empty() {
                let errors: Vec<_> = raises.iter().map(|name| name.text.as_str()).collect();
                text.push_str(&format!(" raise {}", errors.join(", ")));
            }
            if *grouped {
                text = format!("({text})");
            }
            return format!("{text}{or_none}");
        }

        TypeForm::Union => return format!("{held}{args}{or_none}"),
        TypeForm::Any => "any ",
        _ => "",
    };

    match args.is_empty() {
        true => format!("{held}{word}{}{or_none}", one.name.text),
        false => format!("{held}{word}{}[{args}]{or_none}", one.name.text),
    }
}
