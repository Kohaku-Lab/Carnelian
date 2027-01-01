//! How deep the values of an enum may stand inside of each other.
//!
//! Rust copies, compares and frees such a value by functions that call themselves once for each level, which needs more
//! stack the deeper it is. What Python has is no deeper than `DEEPEST` of `carnelian_std::shared::python`.

use crate::backend::python::pickling::Known;
use crate::backend::python::template::filled;
use crate::form::rust::PyEnum;
use crate::layout;
use crate::types::Type;

/// What measures a value.
const DEPTH: &str = include_str!("sources/enums/depth.rs");

/// The functions that measure a value of an enum.
pub fn depth(one: &PyEnum, known: &Known) -> String {
    let ways = one.variants.iter().filter_map(|variant| {
        let parts = variant.fields.iter().enumerate();
        let parts = parts.filter_map(|(at, field)| {
            let name = format!("part{at}");
            let fits = fits(&field.ty, &name, false, known)?;
            Some((format!("{}: {name}", field.name), fits))
        });

        let (names, fits): (Vec<String>, Vec<String>) = parts.unzip();
        let rest = if names.len() < variant.fields.len() { ", .." } else { "" };
        (!names.is_empty()).then(|| {
            let (names, fits) = (names.join(", "), fits.join(" && "));
            format!("super::{}::{} {{ {names}{rest} }} => {fits},", one.name, variant.name)
        })
    });

    let mut ways: Vec<String> = ways.collect();
    if ways.len() < one.variants.len() {
        ways.push("_ => true,".to_owned());
    }
    filled(DEPTH, &[("ENUM", &one.name), ("WAYS", &ways.join("\n            "))])
}

/// The Rust that says whether what stands in a value ends soon enough. `value` is a reference to it.
fn fits(ty: &Type, value: &str, is_own: bool, known: &Known) -> Option<String> {
    let all = |one: &Type| {
        let one = fits(one, "one", false, known)?;
        Some(format!("{value}.iter().all(|one| {one})"))
    };

    match ty {
        Type::Own(one) => fits(one, value, true, known),
        Type::Maybe(one) => {
            let one = fits(one, "one", is_own, known)?;
            Some(format!("{value}.iter().all(|one| {one})"))
        }
        Type::List(one) | Type::Set(one) if is_own => all(one),

        Type::Dict(key, one) if is_own => {
            let parts = [fits(key, "key", false, known), fits(one, "one", false, known)];
            let names = [("key", &parts[0]), ("one", &parts[1])];
            let names = names.map(|(name, part)| if part.is_some() { name } else { "_" });
            let inside = joined(parts)?;
            Some(format!("{value}.iter().all(|({}, {})| {inside})", names[0], names[1]))
        }
        Type::Tuple(all) => joined(
            all.iter()
                .enumerate()
                .map(|(at, one)| fits(one, &format!("(&{value}.{at})"), false, known)),
        ),

        Type::Enum(one) if !one.members.is_empty() => {
            let union = format!("super::{}", layout::type_name(&one.name));
            let ways = one.members.iter().filter_map(|ty| {
                let tag = layout::variant_name(&ty.tag());
                Some(format!("{union}::{tag}(one) => {}, ", fits(ty, "one", false, known)?))
            });
            let ways: Vec<String> = ways.collect();
            let rest = if ways.len() < one.members.len() { "_ => true" } else { "" };
            (!ways.is_empty()).then(|| format!("match {value} {{ {}{rest} }}", ways.concat()))
        }
        _ => known.deep(ty).map(|class| format!("{class}::crn_fits({value}, left)")),
    }
}

/// All of several conditions, if there is one.
fn joined(all: impl IntoIterator<Item = Option<String>>) -> Option<String> {
    let all: Vec<String> = all.into_iter().flatten().collect();
    (!all.is_empty()).then(|| all.join(" && "))
}
