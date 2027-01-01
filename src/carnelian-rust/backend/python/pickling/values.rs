//! How a value goes through `pickle`, by its type.

use std::collections::BTreeSet;

use crate::backend::python::exports::outside;
use crate::form::rust::Binding;
use crate::homes::Home;
use crate::layout;
use crate::stdlib::python_value;
use crate::types::{Named, Type};

/// Where the helpers are.
pub const AT: &str = "carnelian_std::shared::python::pickled";

/// The classes and enums that Python has, by their names in Rust from inside of the binding.
pub struct Known {
    all: BTreeSet<String>,
    /// Those whose values can stand right inside of each other without an end.
    deep: BTreeSet<String>,
}

impl Known {
    /// Those of a binding, and of the files that it uses.
    pub fn of(one: &Binding) -> Self {
        let classes = one.classes.iter().map(|class| &class.name);
        let own = classes.chain(one.enums.iter().map(|one| &one.name));
        let near = one.near.iter().filter(|near| !near.is_error).map(|near| near.rust.clone());
        let all = own.map(|name| format!("super::{name}")).chain(near).collect();

        let own = one.enums.iter().filter(|one| one.is_deep);
        let near = one.near.iter().filter(|near| near.is_deep).map(|near| near.rust.clone());
        let deep = own.map(|one| format!("super::{}", one.name)).chain(near).collect();
        Self { all, deep }
    }

    /// The class of Python for an enum whose values can stand right inside of each other without an end.
    pub fn deep(&self, ty: &Type) -> Option<String> {
        self.wrapper(ty).filter(|_| self.deep.contains(&outside(ty, Home::Shared)))
    }

    /// The class of Python for a class or an enum, as its own binding has it.
    fn wrapper(&self, ty: &Type) -> Option<String> {
        let name = outside(ty, Home::Shared);
        let (path, last) = name.rsplit_once("::").filter(|_| self.all.contains(&name))?;
        Some(format!("{path}::python::{last}"))
    }

    /// What in a type has no way through `pickle`.
    pub fn missing<'a>(&self, ty: &'a Type) -> Option<&'a Type> {
        match ty {
            Type::List(one) | Type::Set(one) | Type::Maybe(one) | Type::Own(one) => {
                self.missing(one)
            }
            Type::Dict(key, one) => self.missing(key).or_else(|| self.missing(one)),
            Type::Tuple(all) => all.iter().find_map(|one| self.missing(one)),

            Type::Enum(one) if !one.members.is_empty() => {
                one.members.iter().find_map(|one| self.missing(one))
            }
            Type::Class(name, _) if python_value(name).is_some() => None,
            Type::Enum(one) if python_value(&one.name).is_some() => None,
            Type::Class(..) | Type::Enum(_) => self.wrapper(ty).is_none().then_some(ty),

            Type::Distinct(_, inside) => self.missing(inside),
            Type::Int | Type::BigInt | Type::Float | Type::Bool | Type::Str => None,
            Type::Bytes | Type::Sized(_) | Type::None => None,
            _ => Some(ty),
        }
    }

    /// The Rust that gives `pickle` a value. `value` is a reference to it, and `from` leads out.
    pub fn out(&self, ty: &Type, value: &str, is_own: bool) -> String {
        if is_plain(ty) {
            return format!("crn::ToPython::to_python({value}, from.py(), crn::Owns::All)");
        }

        match ty {
            Type::Own(inside) => self.out(inside, value, true),
            Type::Maybe(inside) => {
                let one = self.out(inside, "one", is_own);
                format!("from.maybe({}.as_ref().map(|one| {one}))", at(value))
            }

            Type::Tuple(all) => {
                let whole = at(value);
                let all = all.iter().enumerate();
                let all = all.map(|(at, ty)| self.out(ty, &format!("&{whole}.{at}"), false));
                format!("from.tuple([{}])", all.collect::<Vec<_>>().join(", "))
            }

            Type::Enum(one) if !one.members.is_empty() => self.union_out(one, value),
            Type::Enum(_) => {
                let wrapper = self.wrapper(ty).unwrap_or_default();
                let out = format!("from.variant::<{wrapper}, _>({value}, {wrapper}::crn_parts)");

                match self.deep(ty) {
                    Some(_) => format!("{wrapper}::crn_shallow({value}).and_then(|()| {out})"),
                    None => out,
                }
            }
            Type::Class(..) => {
                let wrapper = self.wrapper(ty).unwrap_or_default();
                match is_own {
                    true => format!("{wrapper}::crn_parts({value}, from)"),
                    false => format!("{wrapper}::crn_kept({value}, from)"),
                }
            }

            ty if is_own => self.items_out(ty, value),
            ty => {
                let all = self.items_out(ty, "all");
                format!("from.shared({value}, |all, from| {all})")
            }
        }
    }

    /// The same for what is in a collection.
    fn items_out(&self, ty: &Type, value: &str) -> String {
        match ty {
            // A set goes as a list, which keeps its order.
            Type::List(item) if is_plain(item) => {
                format!("crn::ToPython::to_python({value}, from.py(), crn::Owns::All)")
            }

            Type::List(item) | Type::Set(item) => {
                let one = self.out(item, "one", false);
                format!("from.list({}.iter().map(|one| {one}))", at(value))
            }

            Type::Dict(key, item) => {
                let (key, item) = (self.out(key, "key", false), self.out(item, "one", false));
                format!(
                    "from.list({}.iter().map(|(key, one)| from.tuple([{key}, {item}])))",
                    at(value)
                )
            }
            ty => self.out(ty, value, true),
        }
    }

    /// The Rust that makes a value again from `given`, a reference to what `pickle` has.
    pub fn back(&self, ty: &Type, given: &str, is_own: bool) -> String {
        if is_plain(ty) {
            return format!("crn::FromPython::from_python({given})");
        }

        match ty {
            Type::Own(inside) => self.back(inside, given, true),
            Type::Maybe(inside) => {
                format!("pickled::maybe({given}, |one| {})", self.back(inside, "one", is_own))
            }

            Type::Tuple(all) => {
                let count = all.len();
                let all = all.iter().enumerate().map(|(at, ty)| {
                    format!("{}?, ", self.back(ty, &format!("&all.get_item({at})?"), false))
                });
                let all: String = all.collect();
                format!("pickled::tuple({given}, {count}).and_then(|all| Ok(({all})))")
            }

            Type::Enum(one) if !one.members.is_empty() => self.union_back(one, given),
            Type::Enum(_) => format!("crn::FromPython::from_python({given})"),
            Type::Class(..) => {
                let wrapper = self.wrapper(ty).unwrap_or_default();
                match is_own {
                    true => format!("pickled::named({given}, {wrapper}::crn_filled)"),
                    false => format!("{wrapper}::crn_back({given})"),
                }
            }

            ty if is_own => self.items_back(ty, given),
            ty => {
                let all = self.items_back(ty, "all");
                format!("pickled::back({given}, |all| {all}.map(crn::held))")
            }
        }
    }

    /// The same for what is in a collection.
    fn items_back(&self, ty: &Type, given: &str) -> String {
        match ty {
            Type::List(item) if is_plain(item) => format!("crn::FromPython::from_python({given})"),
            Type::List(item) | Type::Set(item) => {
                let all = outside(ty, Home::Own);
                let one = self.back(item, "one", false);
                format!("pickled::list::<_, {all}>({given}, |one| {one})")
            }

            Type::Dict(key, item) => {
                let all = outside(ty, Home::Own);
                let key = self.back(key, "&all.get_item(0)?", false);
                let item = self.back(item, "&all.get_item(1)?", false);
                format!(
                    "pickled::list::<_, {all}>({given}, \
                     |one| pickled::tuple(one, 2).and_then(|all| Ok(({key}?, {item}?))))"
                )
            }
            ty => self.back(ty, given, true),
        }
    }
}

impl Known {
    /// The Rust that gives `pickle` a value of a union, behind the name of its type.
    fn union_out(&self, one: &Named, value: &str) -> String {
        let union = format!("super::{}", layout::type_name(&one.name));
        let ways = one.members.iter().map(|ty| {
            let (tag, out) = (layout::variant_name(&ty.tag()), self.out(ty, "one", false));
            format!("{union}::{tag}(one) => from.all({:?}, [{out}]), ", ty.to_string())
        });
        let ways: String = ways.collect();
        format!("match {value} {{ {ways} }}")
    }

    /// The Rust that makes a value of a union again.
    fn union_back(&self, one: &Named, given: &str) -> String {
        let union = format!("super::{}", layout::type_name(&one.name));
        let ways = one.members.iter().map(|ty| {
            let tag = layout::variant_name(&ty.tag());
            let back = self.back(ty, "&pickled::sized(parts, 1)?.get_item(0)?", false);
            format!("{:?} => {back}.map({union}::{tag}), ", ty.to_string())
        });
        let ways: String = ways.collect();
        format!(
            "pickled::named({given}, |what, parts| match what {{ {ways} _ => Err(pickled::other()) }})"
        )
    }
}

/// The place that a reference leads to, where a method or a field follows.
fn at(value: &str) -> String {
    match value.strip_prefix('&') {
        Some(place) if !place.starts_with(['&', '*', '(']) => place.to_owned(),
        Some(_) => format!("({value})"),
        None => value.to_owned(),
    }
}

/// Whether nothing in a value can lead to another thing.
fn is_plain(ty: &Type) -> bool {
    match ty {
        Type::Maybe(_) | Type::Own(_) | Type::Tuple(_) => false,
        Type::List(_) | Type::Set(_) | Type::Dict(..) => false,
        // A value of `std` cannot change.
        Type::Class(name, _) => python_value(name).is_some(),
        Type::Enum(one) => python_value(&one.name).is_some(),
        _ => true,
    }
}
