//! The `.pyi` stub: what an editor and a type checker know about the extension module.

use crate::lower::forms::{Binding, Owns, PyClass, PyEnum, PyFunction, PyParam};
use crate::types::Type;

/// The first line of a stub.
pub const HEAD: &str = "# Made by Carnelian. Change the `.crn` files, and run `carnelian stubs`.\n";

/// Stands before a name that has to be imported, until all of them are known.
const IMPORTED: char = '\0';

/// The stub for what several files show to Python.
pub fn stubs(all: &[Binding]) -> String {
    let mut parts = Vec::new();
    for one in all {
        parts.extend(one.errors.iter().map(error));
        parts.extend(one.enums.iter().map(enumeration));
        parts.extend(one.classes.iter().map(class));
        parts.extend(one.functions.iter().map(|one| function(one, None)));
    }
    let body = parts.join("\n");

    // Only the names that stand in it. A class of the program may be called like one of them.
    let is_taken = |name: &str| body.contains(&format!("class {name}:"));
    let mut used = Vec::new();
    let mut written = body.clone();
    for name in ["Iterator", "Mapping", "Sequence", "Set"] {
        let marked = format!("{IMPORTED}{name}");
        if body.contains(&marked) {
            let own = if is_taken(name) { format!("_{name}") } else { name.to_owned() };
            used.push(if is_taken(name) { format!("{name} as {own}") } else { own.clone() });
            written = written.replace(&marked, &own);
        }
    }

    let mut head = HEAD.to_owned();
    if !used.is_empty() {
        head += &format!("from collections.abc import {}\n", used.join(", "));
    }
    format!("{head}\n{written}")
}

/// The lines of a text that says what something is for.
fn doc(text: &Option<String>, deep: usize) -> String {
    let Some(text) = text else {
        return String::new();
    };

    let space = "    ".repeat(deep);
    let text = text.replace('\\', "\\\\").replace('"', "\\\"");
    let lines: Vec<String> = text.lines().map(|line| format!("{space}{line}")).collect();
    let end = if lines.len() > 1 { format!("\n{space}") } else { String::new() };
    format!("{space}\"\"\"{}{end}\"\"\"\n", lines.join("\n").trim_start())
        .replace(&format!("\n{space}\n"), "\n\n")
}

/// `head:` and the lines below it, or `head: ...` when there are none.
fn block(head: &str, lines: &str) -> String {
    match lines.is_empty() {
        true => format!("{head}: ...\n"),
        false => format!("{head}:\n{lines}"),
    }
}

/// An exception with its fields.
fn error(one: &PyClass) -> String {
    let fields = one.fields.iter().filter(|field| field.is_public);
    let fields: String =
        fields.map(|field| format!("    {}: {}\n", field.python(), read(&field.ty))).collect();
    block(&format!("class {}(Exception)", one.python), &(doc(&one.doc, 1) + &fields))
}

/// A class with its fields and methods.
fn class(one: &PyClass) -> String {
    let fields = one.fields.iter().filter(|field| field.is_public).map(field);
    let mut me = "cls".to_owned();
    while one.fields.iter().any(|field| field.python() == me) {
        me.insert(0, '_');
    }

    let taken = one.maker.as_ref().map_or(&one.fields, |maker| &maker.params);
    let params = params(taken, Some(&me));
    let make = format!("    def __new__({params}) -> {}: ...\n", one.python);
    let has_equal = one.is_equal || one.methods.iter().any(|method| method.name == "__eq__");
    let same = has_equal.then(|| "    def __eq__(self, other: object) -> bool: ...\n".to_owned());
    let methods = one.methods.iter().filter(|method| method.name != "__eq__");
    let methods = methods.map(|method| function(method, Some("self")));

    let parts: String = fields.chain([make]).chain(same).chain(methods).collect();
    format!("class {}:\n{}{parts}", one.python, doc(&one.doc, 1))
}

/// An enum. Each variant that holds something is a class below it, and any other one is a value.
fn enumeration(one: &PyEnum) -> String {
    let mut lines = doc(&one.doc, 1);

    for variant in &one.variants {
        if variant.fields.is_empty() {
            lines += &format!("    {}: {}\n", variant.python, one.python);
            continue;
        }

        let full = format!("{}.{}", one.python, variant.python);
        lines += &format!("    class {}({}):\n", variant.python, one.python);
        let names: String =
            variant.fields.iter().map(|field| format!("{:?}, ", field.python())).collect();
        lines += &format!("        __match_args__ = ({})\n", names.trim_end());
        lines += &format!(
            "        def __new__({}) -> {full}: ...\n",
            params(&variant.fields, Some("cls"))
        );

        for field in &variant.fields {
            let (name, ty) = (field.python(), read(&field.ty));
            lines += &format!("        @property\n        def {name}(self) -> {ty}: ...\n");
        }
    }

    lines += "    def __eq__(self, other: object) -> bool: ...\n";
    if one.is_key {
        lines += "    def __hash__(self) -> int: ...\n";
    }
    let methods = one.methods.iter().map(|method| function(method, Some("self")));
    lines += &methods.collect::<String>();
    format!("class {}:\n{lines}", one.python)
}

/// A field. A list, a dict or a set in it is only looked at, and changes when it gets another one.
fn field(one: &PyParam) -> String {
    let (name, ty) = (one.python(), read(&one.ty));

    match one.ty.bare() {
        Type::List(_) | Type::Dict(..) | Type::Set(_) => format!(
            "    @property
    def {name}(self) -> {ty}: ...
    @{name}.setter
    def {name}(self, value: {}) -> None: ...
",
            taken(one)
        ),
        _ => format!("    {name}: {ty}\n"),
    }
}

/// A function, or a method that begins with `me`.
fn function(one: &PyFunction, me: Option<&str>) -> String {
    let deep = if me.is_some() { "    " } else { "" };
    let gives = match one.owns {
        Owns::Nothing => read(&one.gives),
        Owns::Outside => outside(&one.gives),
        Owns::All => own(&one.gives),
    };

    let (gives, more) = match one.name.as_str() {
        "__iter__" => match &one.gives {
            Type::List(item) => (format!("{IMPORTED}Iterator[{}]", read(item)), ""),
            _ => (gives, ""),
        },
        "__exit__" => (gives, ", kind: object, error: object, trace: object"),
        _ => (gives, ""),
    };
    let head = format!("{deep}def {}({}{more}) -> {gives}", one.name, params(&one.params, me));
    block(&head, &doc(&one.doc, if me.is_some() { 2 } else { 1 }))
}

/// The parameters with their types and defaults, behind `me`.
fn params(all: &[PyParam], me: Option<&str>) -> String {
    let all = all.iter().map(|one| {
        let default = one.default.as_ref();
        let default = default.map_or(String::new(), |default| format!(" = {}", default.written));
        format!("{}: {}{default}", one.python(), taken(one))
    });

    let all: Vec<String> = me.map(str::to_owned).into_iter().chain(all).collect();
    all.join(", ")
}

/// The type of an argument.
fn taken(one: &PyParam) -> String {
    match (one.way, &one.ty) {
        (_, Type::Maybe(inner)) => format!("{} | None", argument(inner)),
        (way, ty) if way.is_changed() => own(ty),
        (_, ty) => argument(ty),
    }
}

/// The type of a value that a function takes and leaves as it is.
fn argument(ty: &Type) -> String {
    match ty {
        Type::List(item) => format!("{IMPORTED}Sequence[{}]", own(item)),
        Type::Set(item) => format!("{IMPORTED}Set[{}]", own(item)),
        ty => own(ty),
    }
}

/// The type of what can only be looked at.
fn read(ty: &Type) -> String {
    match ty {
        Type::List(item) => format!("{IMPORTED}Sequence[{}]", read(item)),
        Type::Set(item) => format!("{IMPORTED}Set[{}]", read(item)),
        Type::Dict(key, value) => format!("{IMPORTED}Mapping[{}, {}]", own(key), read(value)),
        ty => with_parts(ty, read),
    }
}

/// The type of a new list, dict or set with things in it that can only be looked at.
fn outside(ty: &Type) -> String {
    match ty {
        Type::Maybe(inner) => format!("{} | None", outside(inner)),
        ty => with_parts(ty, read),
    }
}

/// The type of a value that nobody else has.
fn own(ty: &Type) -> String {
    with_parts(ty, own)
}

/// A type as Python writes it, where `part` says how those in it are written.
fn with_parts(ty: &Type, part: fn(&Type) -> String) -> String {
    match ty {
        Type::List(item) => format!("list[{}]", part(item)),
        Type::Set(item) => format!("set[{}]", part(item)),
        Type::Dict(key, value) => format!("dict[{}, {}]", own(key), part(value)),
        Type::Tuple(parts) => {
            format!("tuple[{}]", parts.iter().map(part).collect::<Vec<_>>().join(", "))
        }
        Type::Maybe(inner) => format!("{} | None", part(inner)),

        // Python has one int and one float.
        ty => ty.widened().to_string(),
    }
}
