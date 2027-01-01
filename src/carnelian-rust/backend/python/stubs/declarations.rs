//! The `.pyi` stub: what an editor and a type checker know about the extension module.

use crate::backend::python::stubs::layout::{declarations, imports, match_args, signature};
use crate::backend::python::stubs::literals::literal;
use crate::form::rust::{Binding, Placing, PyClass, PyEnum, PyFunction, PyParam, Way};
use crate::program::MethodKind;
use crate::program::Passing;
use crate::types::Type;

/// The first line of a stub.
pub const HEAD: &str = "# Made by Carnelian. Change the `.crn` files, and run `carnelian stubs`.\n";

/// Stands before a name that has to be imported, until all of them are known.
pub(super) const IMPORTED: char = '\0';

/// The stub for what several files show to Python.
pub fn stubs(all: &[Binding]) -> String {
    let mut parts = Vec::new();
    for one in all {
        parts.extend(one.errors.iter().map(error));
        parts.extend(one.enums.iter().map(enumeration));
        parts.extend(one.classes.iter().map(class));
        parts.extend(one.functions.iter().map(|one| function(one, 0, None, None)));
    }
    imports(all, declarations(parts))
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

/// The docstring that stands before a class body.
fn header(text: &Option<String>) -> String {
    if text.is_some() {
        doc(text, 1) + "\n"
    } else {
        String::new()
    }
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
    let base = one.base.as_ref().map_or("Exception", |(_, name)| name);
    block(&format!("class {}({base})", one.python), &(header(&one.doc) + &fields))
}

/// A class with its constants, fields and methods.
fn class(one: &PyClass) -> String {
    let consts = one
        .consts
        .iter()
        .map(|item| format!("    {}: {IMPORTED}ClassVar[{}]\n", item.python, read(&item.ty)));
    let fields = one.fields.iter().filter(|field| field.is_public).map(field);
    let mut me = "cls".to_owned();
    while one.fields.iter().any(|field| field.python() == me) {
        me.insert(0, '_');
    }

    let params = params(&one.taken(), Some(&me));
    let make = signature(1, "__new__", params, &one.python, "");
    let has_equal = one.is_equal || one.methods.iter().any(|method| method.name == "__eq__");
    let same = has_equal.then(|| "    def __eq__(self, other: object) -> bool: ...\n".to_owned());
    let methods = one.methods.iter().filter(|method| method.name != "__eq__");
    let parts: String = consts.chain(fields).chain([make]).chain(same).collect();
    let rest = method_lines(methods, &one.python);
    format!("class {}:\n{}{parts}{rest}", one.python, header(&one.doc))
}

/// An enum. Each variant that holds something is a class below it, and any other one is a value.
fn enumeration(one: &PyEnum) -> String {
    let mut lines = header(&one.doc);
    for item in &one.consts {
        lines += &format!("    {}: {IMPORTED}ClassVar[{}]\n", item.python, read(&item.ty));
    }

    for variant in &one.variants {
        if variant.fields.is_empty() {
            lines += &format!("    {}: {}\n", variant.python, one.python);
            continue;
        }

        if !lines.is_empty() && !lines.ends_with("\n\n") {
            lines.push('\n');
        }
        let full = format!("{}.{}", one.python, variant.python);
        lines += &format!("    class {}({}):\n", variant.python, one.python);
        let names: Vec<String> =
            variant.fields.iter().map(|field| format!("{:?}", field.python())).collect();
        lines += &match_args(&names);
        lines += &signature(2, "__new__", params(&variant.fields, Some("cls")), &full, "");

        for field in &variant.fields {
            let (name, ty) = (field.python(), read(&field.ty));
            lines += &format!("        @property\n        def {name}(self) -> {ty}: ...\n");
        }
        lines.push('\n');
    }

    lines += "    def __eq__(self, other: object) -> bool: ...\n";
    if one.is_key {
        lines += "    def __hash__(self) -> int: ...\n";
    }
    lines += &method_lines(one.methods.iter(), &one.python);
    format!("class {}:\n{lines}", one.python)
}

/// A field. A list, a dict or a set in it is only looked at, and changes when it gets another one, unless the
/// object owns it.
fn field(one: &PyParam) -> String {
    let ty = if one.way.is_placed() { live(&one.ty) } else { read(&one.ty) };
    let name = one.python();

    match one.ty.bare().held().bare() {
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

/// Methods of the class `of`, separated by a blank line after each documented one.
fn method_lines<'a>(methods: impl Iterator<Item = &'a PyFunction>, of: &str) -> String {
    let mut lines = String::new();
    for method in methods {
        if lines.ends_with("\"\"\"\n") {
            lines.push('\n');
        }
        if let Some(mark) = method.method_kind.mark() {
            lines += &format!("    {mark}\n");
        }

        match method.method_kind {
            MethodKind::Instance | MethodKind::Property => {
                lines += &function(method, 1, Some("self"), Some(of));
            }
            MethodKind::Static => lines += &function(method, 1, None, Some(of)),

            MethodKind::Class => {
                let mut cls = "cls".to_owned();
                while method.params.iter().any(|p| p.python() == cls) {
                    cls.insert(0, '_');
                }
                lines += &function(method, 1, Some(&cls), Some(of));
            }
        }
    }
    lines
}

/// A function, or a method of the class `of` at indentation `deep` that begins with `me`.
fn function(one: &PyFunction, deep: usize, me: Option<&str>, of: Option<&str>) -> String {
    let gives = if one.gives.has_own_parts() { live(&one.gives) } else { own(&one.gives) };

    let mut args = params(&one.params, me);
    if one.name == "__exit__" {
        args = params(&[], me);
        args.extend(["kind: object", "error: object", "trace: object"].map(str::to_owned));
    }
    let result = match (one.name.as_str(), &one.gives) {
        ("__iter__", Type::List(item)) => format!("{IMPORTED}Iterator[{}]", read(item)),
        _ => of.filter(|_| one.gives_itself).map_or(gives, str::to_owned),
    };
    signature(deep, &one.name, args, &result, &doc(&one.doc, deep + 1))
}

/// The parameters with their types and defaults, behind `me`.
fn params(all: &[PyParam], me: Option<&str>) -> Vec<String> {
    let star = PyParam::star_before(all);
    let all = all.iter().map(|one| {
        let default = one.default.as_ref();
        let default =
            default.map_or(String::new(), |default| format!(" = {}", literal(&default.written)));
        format!("{}{}: {}{default}", one.passing.prefix(), one.python(), taken(one))
    });

    let mut args: Vec<_> = me.map(str::to_owned).into_iter().chain(all).collect();
    if let Some(at) = star {
        args.insert(at + usize::from(me.is_some()), "*".to_owned());
    }
    args
}

/// The type of an argument.
fn taken(one: &PyParam) -> String {
    match (one.passing, &one.ty) {
        (Passing::Args, Type::List(item)) | (Passing::Options, Type::Dict(_, item)) => {
            return argument(item)
        }
        _ => {}
    }
    match (one.way, &one.ty) {
        (way, ty) if way.is_changed() => own(ty),
        (Way::Placed(Placing::Change | Placing::Move), ty) => live(ty),
        (_, ty) => argument(ty),
    }
}

/// The type of a value that a function takes and leaves as it is.
fn argument(ty: &Type) -> String {
    match ty {
        Type::Own(inner) => argument(inner),
        Type::Maybe(inner) => format!("{} | None", argument(inner)),
        Type::List(item) => format!("{IMPORTED}Sequence[{}]", own(item)),
        Type::Set(item) => format!("{IMPORTED}Set[{}]", own(item)),
        ty => own(ty),
    }
}

/// The type of what an object owns. A list or a dict of it changes there.
fn live(ty: &Type) -> String {
    match ty {
        Type::Own(inner) => live(inner),
        Type::Maybe(inner) => format!("{} | None", live(inner)),
        Type::List(item) => format!("{IMPORTED}MutableSequence[{}]", live_part(item)),
        Type::Dict(key, value) => {
            format!("{IMPORTED}MutableMapping[{}, {}]", own(key), live_part(value))
        }
        ty => read(ty),
    }
}

/// The type of one in such a list or dict. Without `own` it is a pointer or a value.
fn live_part(ty: &Type) -> String {
    match ty {
        Type::Own(inner) => live(inner),
        ty => read(ty),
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

/// The type of a value that nobody else has.
fn own(ty: &Type) -> String {
    with_parts(ty, own)
}

/// A Python class or alias, subject to renaming at import time.
fn standard(name: &str) -> Option<String> {
    crate::stdlib::python_value(name).map(|(_, name)| format!("{IMPORTED}{name}"))
}

/// A type as Python writes it, where `part` says how those in it are written.
fn with_parts(ty: &Type, part: fn(&Type) -> String) -> String {
    match ty {
        Type::Own(inner) => part(inner),
        Type::List(item) => format!("list[{}]", part(item)),
        Type::Set(item) => format!("set[{}]", part(item)),
        Type::Dict(key, value) => format!("dict[{}, {}]", own(key), part(value)),
        Type::Tuple(parts) => {
            format!("tuple[{}]", parts.iter().map(part).collect::<Vec<_>>().join(", "))
        }
        Type::Maybe(inner) => format!("{} | None", part(inner)),

        Type::Enum(one) if !one.members.is_empty() => {
            one.members.iter().map(part).collect::<Vec<_>>().join(" | ")
        }
        Type::Class(name, _) => standard(name).unwrap_or_else(|| ty.to_string()),
        Type::Enum(one) => standard(&one.name).unwrap_or_else(|| ty.to_string()),
        Type::Distinct(_, base) => own(base),
        Type::BigInt => "int".to_owned(),
        // Python has one int and one float.
        ty => ty.widened().to_string(),
    }
}
