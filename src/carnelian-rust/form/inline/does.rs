//! What a value does while it is worked out.

use std::collections::HashMap;

use crate::form::inline::said::count_value;
use crate::form::rust::{Expr, Helper};

/// How much a value does while it is worked out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Does {
    /// It is written in the program.
    Nothing,
    /// It only names variables, or makes something new of them.
    Names,
    /// It looks into something for as long as the line runs.
    Looks,
    /// It changes something, or calls a function that may do anything.
    Acts,
}

/// What a value does, with all that is in it.
pub fn does(value: &Expr) -> Does {
    let Some(parts) = value.parts() else { return Does::Acts };
    parts.into_iter().map(does).max().unwrap_or(Does::Nothing).max(itself(value))
}

/// What a value does besides its parts.
pub fn itself(value: &Expr) -> Does {
    match value {
        Expr::Int(_) | Expr::Float(_) | Expr::Bool(_) | Expr::Text(_) | Expr::Bytes(_) => {
            Does::Nothing
        }
        Expr::Unit | Expr::Line(_) => Does::Nothing,
        Expr::NoItems | Expr::NoItemsOf(_) | Expr::NoEntries | Expr::NoEntriesOf(_) => {
            Does::Nothing
        }
        Expr::NoMembers | Expr::NoMembersOf(_) => Does::Nothing,

        // Making a text its own costs something, and shows nothing.
        Expr::Method { name, .. } => match name.as_str() {
            "to_owned" | "to_vec" | "clone" | "as_str" | "as_slice" | "as_ref" | "len" => {
                Does::Names
            }
            "borrow" => Does::Looks,
            _ => Does::Acts,
        },
        Expr::Call { function, .. } if function == "Some" => Does::Names,
        Expr::Call { function, .. } if function.ends_with("Ref::from") => Does::Names,

        Expr::Help { helper, .. } if QUIET_HELPERS.contains(helper) => Does::Names,
        Expr::Help { .. } => Does::Acts,
        Expr::Name(text) => of_code(text),
        Expr::Written(parts) => of_text(parts),
        Expr::BorrowMut(_) => Does::Acts,
        Expr::Call { .. } | Expr::Invoke { .. } | Expr::HelpAs { .. } => Does::Acts,
        Expr::Await(_) | Expr::Try(_) | Expr::Return(_) => Does::Acts,
        Expr::Format { prints: true, .. } => Does::Acts,
        _ => Does::Names,
    }
}

/// Calls in Rust that is written out which change nothing.
const QUIET: [&str; 44] = [
    "Some",
    "abs",
    "all",
    "any",
    "as_bytes",
    "as_ref",
    "as_str",
    "borrow",
    "chars",
    "clone",
    "cloned",
    "concat",
    "contains",
    "contains_key",
    "copied",
    "count",
    "count_ones",
    "ends_with",
    "fract",
    "get",
    "is_ascii",
    "is_disjoint",
    "is_empty",
    "is_subset",
    "is_superset",
    "is_whitespace",
    "iter",
    "join",
    "keys",
    "leading_zeros",
    "len",
    "map",
    "repeat",
    "starts_with",
    "strip_prefix",
    "strip_suffix",
    "to_lowercase",
    "to_owned",
    "to_uppercase",
    "to_vec",
    "trim",
    "unsigned_abs",
    "unwrap_or",
    "values",
];

/// Helpers that change nothing and call no function of the program.
const QUIET_HELPERS: [Helper; 34] = [
    Helper::Abs,
    Helper::BytesCount,
    Helper::BytesFind,
    Helper::Capitalize,
    Helper::CharAt,
    Helper::Chr,
    Helper::Cut,
    Helper::Divide,
    Helper::DivideInts,
    Helper::Entry,
    Helper::Exact,
    Helper::First,
    Helper::Fixed,
    Helper::FloatText,
    Helper::FloorDivide,
    Helper::Grouped,
    Helper::Int,
    Helper::IntDivide,
    Helper::IntPower,
    Helper::IsAlpha,
    Helper::IsDigit,
    Helper::IsSpace,
    Helper::Item,
    Helper::Join,
    Helper::Ljust,
    Helper::Ord,
    Helper::Power,
    Helper::Remainder,
    Helper::Rjust,
    Helper::Round,
    Helper::Slice,
    Helper::TextCount,
    Helper::TextFind,
    Helper::TextSlice,
];

/// What Rust that is written out does.
fn of_text(parts: &[Result<String, Expr>]) -> Does {
    let texts = parts.iter().filter_map(|part| part.as_ref().ok());
    texts.map(|text| of_code(text)).max().unwrap_or(Does::Names)
}

/// What a piece of Rust does, by the names of what it calls.
fn of_code(text: &str) -> Does {
    let is_word = |one: char| one.is_alphanumeric() || one == '_';
    let mut calls = text.match_indices('(').map(|(at, _)| {
        let word = text[..at].rsplit(|one| !is_word(one)).next().unwrap_or_default();
        let is_macro = text[..at].ends_with('!');
        (word, is_macro)
    });

    let is_loud =
        calls.any(|(word, is_macro)| is_macro || (!word.is_empty() && !QUIET.contains(&word)));
    match (is_loud || text.contains("=> {") || text.contains("&mut "), text.contains("borrow(")) {
        (true, _) => Does::Acts,
        (_, true) => Does::Looks,
        _ => Does::Names,
    }
}

/// Whether working out a value may stop the program.
pub fn may_stop(value: &Expr) -> bool {
    let itself = matches!(
        value,
        Expr::Help { .. }
            | Expr::HelpAs { .. }
            | Expr::Written(_)
            | Expr::Binary { .. }
            | Expr::Negate(_)
            | Expr::Call { .. }
            | Expr::Invoke { .. }
    );

    let is_some = matches!(value, Expr::Call { function, .. } if function == "Some");
    (itself && !is_some) || value.parts().is_none_or(|parts| parts.into_iter().any(may_stop))
}

/// Whether this opens something to change it, itself or by asking for what may move.
fn is_changed(value: &Expr) -> bool {
    match value {
        Expr::Method { name, .. } => name == "borrow_mut",
        Expr::Call { function, .. } => function.starts_with("carnelian_std::own::moving::"),
        _ => false,
    }
}

/// Whether a value only names what is there, so that it can be worked out later as well.
pub fn only_names(value: &Expr) -> bool {
    does(value) <= Does::Names
}

/// Whether a value keeps something open until its line is over.
pub fn holds(value: &Expr) -> bool {
    let is_open =
        is_changed(value) || matches!(value, Expr::Method { name, .. } if name == "borrow");
    is_open || value.parts().is_none_or(|parts| parts.into_iter().any(holds))
}

/// Whether a value changes something that is behind a pointer.
pub fn changes(value: &Expr) -> bool {
    let is_open = is_changed(value);
    is_open || value.parts().is_none_or(|parts| parts.into_iter().any(changes))
}

/// The same, where what a closure opens is closed again when that returns.
pub fn opens_to_change(value: &Expr) -> bool {
    let opens = || value.parts().is_none_or(|parts| parts.into_iter().any(opens_to_change));
    is_changed(value) || !matches!(value, Expr::Closure { .. }) && opens()
}

/// Whether a value may change a variable that another one names.
pub fn changes_any(value: &Expr, other: &Expr) -> bool {
    let mut names = HashMap::new();
    count_value(other, &mut names);
    let changed = match value {
        Expr::BorrowMut(inner) => Some(&**inner),
        Expr::Method { on, name, .. } if itself(value) == Does::Acts && name != "borrow_mut" => {
            Some(&**on)
        }
        _ => None,
    };

    let is_named = |one: &Expr| matches!(one, Expr::Name(name) if names.contains_key(name));
    changed.is_some_and(is_named)
        || value.parts().is_none_or(|parts| parts.into_iter().any(|part| changes_any(part, other)))
}

/// Whether a value may take away a variable that another one names. A small value is only copied, but
/// nothing here says which ones are small.
pub fn gives_away(value: &Expr, other: &Expr) -> bool {
    let mut names = HashMap::new();
    count_value(other, &mut names);
    takes_any(value, &names)
}

/// Whether one of these names stands in a value by itself, and not only to be looked at.
pub fn takes_any(value: &Expr, names: &HashMap<String, usize>) -> bool {
    let takes = |one: &Expr| takes_any(one, names);
    match value {
        Expr::Name(name) => names.contains_key(name),
        Expr::Borrow(_) | Expr::BorrowMut(_) | Expr::Deref(_) | Expr::Format { .. } => false,
        Expr::Field { of, .. } => !matches!(&**of, Expr::Name(_)) && takes(of),

        Expr::Method { on, args, .. } => {
            (!matches!(&**on, Expr::Name(_)) && takes(on)) || args.iter().any(takes)
        }
        Expr::Written(parts) => parts.iter().enumerate().any(|(at, part)| {
            let behind = parts.get(at + 1).and_then(|part| part.as_ref().ok());
            let is_looked_at = behind.is_some_and(|text| text.starts_with('.'));
            part.as_ref()
                .is_err_and(|one| !(is_looked_at && matches!(one, Expr::Name(_))) && takes(one))
        }),
        _ => value.parts().is_none_or(|parts| parts.into_iter().any(takes)),
    }
}
