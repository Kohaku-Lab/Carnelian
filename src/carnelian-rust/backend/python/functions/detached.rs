//! A private Rust call over plain values while Python runs other threads.

use crate::backend::python::functions::calling::{free, now};
use crate::backend::python::functions::identity::{count, many};
use crate::backend::python::functions::params::given;
use crate::form::rust::{PyFunction, Way};
use crate::types::Type;

/// A call with the same handles and writebacks as the attached branch.
pub fn run(one: &PyFunction, attached: &str, numbered: bool) -> String {
    let table = free(one, "returned");
    let mut lines = Vec::new();
    if numbered {
        lines.push(format!("let mut {table} = crn::Returned::default();"));
    }
    let across = Across { table: numbered.then_some(&table), sending: true };
    let (args, restore) = across.arguments(one, &mut lines);

    let py = free(one, "py");
    let call = format!("super::detached::{}({args})", one.rust);
    let result = free(one, "ran");
    lines.push(format!("let {result} = crn::run(|| {py}.detach(|| {call}));"));
    lines.extend(restore);
    lines.push(across.result(one, &result));

    let block = lines.join("\n    ");
    if many(&one.params) {
        let objects = free(one, "objects");
        format!(
            "if {objects}.repeated() {{\n    crn::run(|| {attached})\n}} else {{\n    {block}\n}}"
        )
    } else {
        format!("{{\n    {block}\n}}")
    }
}

/// One direction of the conversion between shared and plain values.
struct Across<'a> {
    table: Option<&'a str>,
    sending: bool,
}

impl Across<'_> {
    /// The plain arguments in declaration order and the edits to restore even on failure.
    fn arguments(&self, one: &PyFunction, before: &mut Vec<String>) -> (String, Vec<String>) {
        let mut args = Vec::new();
        let mut restore = Vec::new();
        for (index, p) in one.params.iter().enumerate() {
            let local = free(one, &format!("plain_{index}"));
            if p.way.is_changed() {
                let name = now(one, p);
                if let Some(table) = self.table {
                    before.push(format!("{table}.keep(&{name});"));
                }

                before
                    .push(format!("let mut {local} = std::mem::take(&mut *{name}.borrow_mut());"));
                restore.push(format!("*{name}.borrow_mut() = {local};"));
                args.push(format!("&mut {local}"));
                continue;
            }

            let value = if p.way == Way::Text {
                format!("{}.to_owned()", p.name)
            } else {
                self.value(&p.ty, &given(p), p.way == Way::Value)
            };
            before.push(format!("let {local} = {value};"));
            args.push(local);
        }
        (args.join(", "), restore)
    }

    /// The ordinary call's result type, leaving a declared error unchanged.
    fn result(mut self, one: &PyFunction, result: &str) -> String {
        self.sending = false;
        let value = self.value(&one.gives, "value", !one.returns_handle);
        let mapped = if one.raises.is_empty() || value == "value" {
            value
        } else {
            format!("value.map(|value| {value})")
        };
        match self.table {
            Some(t) => format!("{result}.map(|(value, same)| {{ {t}.same(same); {mapped} }})"),
            None if mapped == "value" => result.to_string(),
            None => format!("{result}.map(|value| {mapped})"),
        }
    }

    /// A plain value or its equivalent with the handles at the indicated layers.
    fn value(&self, ty: &Type, name: &str, own: bool) -> String {
        if count(ty) == 0 {
            return name.to_owned();
        }
        match ty {
            Type::Own(inner) => self.value(inner, name, true),
            Type::Maybe(item) => {
                let inner = self.value(item, "part", false);
                format!("{name}.map(|part| {inner})")
            }

            Type::Tuple(parts) => {
                let items = parts.iter().enumerate().map(|(index, part)| {
                    let item = self.value(part, &format!("{name}.{index}"), false);
                    format!("{item},")
                });
                format!("({})", items.collect::<String>())
            }
            _ => self.collection(ty, name, own),
        }
    }

    /// A numbered collection, or one that cannot occur twice.
    fn collection(&self, ty: &Type, name: &str, own: bool) -> String {
        if own {
            let contents = self.contents(ty, name);
            return match self.table {
                Some(t) => format!("{{ {t}.skip(); {contents} }}"),
                None => contents,
            };
        }

        if self.sending {
            let data = match self.table {
                Some(t) => format!("{t}.read({name})"),
                None => format!("carnelian_std::shared::python::HandleExt::into_inside({name})"),
            };
            return self.contents(ty, &data);
        }

        let contents = self.contents(ty, name);
        match self.table {
            Some(t) if count(ty) > 1 => format!("{t}.give(|{t}| {contents})"),
            Some(t) => format!("{t}.give(|_| {contents})"),
            None => format!("crn::held({contents})"),
        }
    }

    /// The entries or rows inside a collection that can contain further handles.
    fn contents(&self, ty: &Type, name: &str) -> String {
        match ty {
            Type::List(item) if count(item) > 0 => {
                let item = self.value(item, "part", false);
                format!("{name}.into_iter().map(|part| {item}).collect::<Vec<_>>()")
            }
            Type::Dict(_, item) if count(item) > 0 => {
                let item = self.value(item, "part", false);
                format!("{name}.into_iter().map(|(key, part)| (key, {item})).collect::<carnelian_std::Dict<_, _>>()")
            }
            _ => name.to_owned(),
        }
    }
}
