//! What the methods of Rust and the helpers give, as far as that says how to call it.

use crate::form::inline::wrapped;
use crate::form::rust::Expr;
use crate::form::tidy::names::called::nouns::small;

/// What comes out of a call, next to what it is for.
pub enum Gives {
    /// The same, a copy or some of it.
    Same,
    /// One of several.
    OneOf,
    /// How many there are.
    Count,
    /// Something new, which this says.
    New(&'static str),
}

/// What a method or a helper with this name gives.
pub fn gives(name: &str) -> Option<Gives> {
    Some(match name {
        "as_bytes" | "as_deref" | "as_mut" | "as_ref" | "as_slice" | "as_str" | "borrow"
        | "borrow_mut" | "by_ref" | "chars" | "clone" | "cloned" | "collect" | "copied"
        | "enumerate" | "expect" | "filter" | "into" | "into_inside" | "into_iter" | "iter"
        | "iter_mut" | "map_err" | "ok" | "rev" | "skip" | "skip_while" | "take" | "take_while"
        | "to_lowercase" | "to_owned" | "to_uppercase" | "to_vec" | "transpose" | "trim"
        | "trim_end" | "trim_start" | "unwrap" | "unwrap_or" | "unwrap_or_default"
        | "unwrap_or_else" | "with" => Gives::Same,

        "slice" | "slice_step" | "strip" | "take_shared" | "text_slice" | "text_slice_step"
        | "whole" => Gives::Same,

        "best" | "char_at" | "entry" | "first" | "first_at" => Gives::OneOf,

        "get"
        | "get_mut"
        | "get_or_insert_ref_with"
        | "item"
        | "item_mut"
        | "last"
        | "max"
        | "min"
        | "next"
        | "or_insert_ref_with"
        | "pop"
        | "remove" => Gives::OneOf,

        "len" | "count" => Gives::Count,
        "sum" | "sum_floats" => Gives::New("total"),
        "to_bytes" => Gives::New("bytes"),
        "parse_int" | "parse_float" | "round" => Gives::New("number"),
        "open" | "open_to" => Gives::New("file"),
        "lines" => Gives::New("lines"),
        "words" => Gives::New("words"),
        "range" => Gives::New("range"),

        "bool_text" | "decode" | "fixed" | "float_text" | "grouped" | "hex" | "join"
        | "join_text" | "read" | "read_text" | "to_string" => Gives::New("text"),
        _ if name.starts_with("repr") => Gives::New("text"),

        "any" | "all" | "contains" | "contains_key" | "starts_with" | "ends_with" => {
            Gives::New("holds")
        }
        _ if name.starts_with("is_") => Gives::New("holds"),
        _ => return None,
    })
}

/// What a value of this type is, when nothing else says it.
pub fn by_type(ty: Option<&str>, value: Option<&Expr>) -> String {
    let Some(ty) = ty else {
        return if value.is_some_and(is_list) { "items" } else { "value" }.to_owned();
    };

    let mut ty = ty.trim_start_matches(['&', '*']).trim_start_matches("mut ");
    for around in ["Option<", "crn::Shared<", "crn::own::Shared<", "&"] {
        ty = ty.strip_prefix(around).map_or(ty, |inside| inside.trim_end_matches('>'));
    }
    let last = ty.split('<').next().unwrap_or(ty).rsplit("::").next().unwrap_or(ty);
    let is_named = last.len() > 1
        && last.starts_with(|one: char| one.is_uppercase())
        && last.chars().all(char::is_alphanumeric);

    match last {
        "String" | "str" => "text".to_owned(),
        "bool" => "holds".to_owned(),
        "Vec" | "Dict" | "Set" | "HashMap" => "items".to_owned(),
        _ if ty.starts_with('[') => "items".to_owned(),
        _ if last.starts_with("Callback") => "function".to_owned(),
        _ if is_named => small(last.strip_suffix("Ref").unwrap_or(last)),
        _ => "value".to_owned(),
    }
}

/// Whether a value makes a list, a dictionary or a set.
fn is_list(value: &Expr) -> bool {
    matches!(
        wrapped(value).unwrap_or(value),
        Expr::Items(_)
            | Expr::Array(_)
            | Expr::NoItems
            | Expr::NoItemsOf(_)
            | Expr::Filled { .. }
            | Expr::Entries(_)
            | Expr::NoEntries
            | Expr::Members(_)
            | Expr::NoMembers
    )
}
