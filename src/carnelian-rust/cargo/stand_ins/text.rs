//! What stands in for the `.crn` files of a project while its own Rust is looked into.
//!
//! The Rust names what the files declare, and nobody can check the files before the Rust is known. rustdoc never reads
//! what is in a function, so names are enough.

use crate::imports::STAND_IN;
use crate::layout::{name, type_name, variant_name};
use crate::source::SourceFile;
use crate::syntax;
use crate::syntax::tree::{Class, Enum, Function, Item, Trait, TypeName};
use crate::types::Type;

/// The traits that Rust derives for each type of a program.
const DERIVED: &str = "Clone, Debug, PartialEq";

/// Whether a file declares a trait, for which Rust may write an `impl`.
pub fn has_trait(file: &SourceFile) -> bool {
    syntax::parse(file).0.items.iter().any(|item| matches!(item, Item::Trait(_)))
}

/// The Rust with the names of everything that a file declares. What is wrong with the file is said later.
pub fn stand_in(file: &SourceFile) -> String {
    let (module, _) = syntax::parse(file);
    let mut out = String::new();

    for item in &module.items {
        out += &match item {
            Item::Class(one) => class(one),
            Item::Enum(one) => enumeration(one),
            Item::Trait(one) => contract(one),
            Item::Function(one) => function(one, "pub "),

            Item::Const(one) => std::iter::once(&one.name)
                .chain(&one.others)
                .map(|part| format!("pub const {}: () = ();\n", name(&part.text)))
                .collect(),
            // Rust sees nothing of these.
            Item::Alias(_) | Item::Implement(_) => String::new(),
        };
    }

    if !module.exports.is_empty() {
        out += "pub mod python {\n    pub fn add_to() {}\n}\n";
    }
    out
}

/// A class, with nothing in it but its open types.
fn class(one: &Class) -> String {
    let own = type_name(&one.name.text);
    let is_copy = one.derives.iter().any(|name| name.text == "Copy");
    let copied = if is_copy { ", Copy" } else { "" };
    let head = format!("#[doc = {STAND_IN:?}]\n#[derive({DERIVED}{copied})]\npub struct {own}");

    let names: Vec<&str> = one.generics.iter().map(|one| one.name.text.as_str()).collect();
    match names.is_empty() {
        true => format!("{head};\n"),
        false => {
            let names = names.join(", ");
            format!("{head}<{names}>(pub std::marker::PhantomData<({names},)>);\n")
        }
    }
}

/// An enum with the names of its variants. A small one is copied by Rust itself.
fn enumeration(one: &Enum) -> String {
    let is_small = |ty: &TypeName| {
        let known = Type::named(&ty.name.text);
        ty.args.is_empty() && known.is_some_and(|ty| ty.is_plain())
    };
    let is_copy = one.variants.iter().flat_map(|one| &one.parts).all(|part| is_small(&part.ty));
    let copied = if is_copy { ", Copy" } else { "" };

    let variants: Vec<String> =
        one.variants.iter().map(|one| variant_name(&one.name.text)).collect();
    let own = type_name(&one.name.text);
    let variants = variants.join(", ");
    format!(
        "#[doc = {STAND_IN:?}]\n#[derive({DERIVED}{copied})]\npub enum {own} {{ {variants} }}\n"
    )
}

/// A trait with the names of its methods.
fn contract(one: &Trait) -> String {
    let methods = one.needed.iter().chain(&one.methods);
    let methods: String = methods.map(|one| function(one, "    ")).collect();
    format!("#[doc = {STAND_IN:?}]\npub trait {} {{\n{methods}}}\n", type_name(&one.name.text))
}

/// A function that takes nothing.
fn function(one: &Function, before: &str) -> String {
    format!("#[doc = {STAND_IN:?}]\n{before}fn {}() {{}}\n", name(&one.name.text))
}
