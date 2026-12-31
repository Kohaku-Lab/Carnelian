//! What a value does while it is worked out.

use crate::contracts::{called, is_quiet};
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

/// When somebody asks what a value does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    /// Other steps still look for lines that they know, so that what only makes something new counts as a call.
    Early,
    /// Every line has its shape.
    Late,
}

/// What is worked out together with a value. A function that is kept takes what it needs along, and runs later.
pub fn parts(value: &Expr) -> Option<Vec<&Expr>> {
    match value {
        Expr::Stored { .. } if is_function(value) => Some(Vec::new()),
        _ => value.parts(),
    }
}

/// Whether this makes a function that is kept.
pub fn is_function(value: &Expr) -> bool {
    match value {
        Expr::Stored { function, .. } => {
            matches!(**function, Expr::Function { .. } | Expr::Closure { .. })
        }
        Expr::Call { function, args } => {
            function == "std::rc::Rc::new" && args.iter().all(is_function)
        }
        _ => false,
    }
}

/// What a value only puts behind a new pointer, or into an option or a result.
pub fn wrapped(value: &Expr) -> Option<&Expr> {
    match value {
        Expr::Call { function, args } if matches!(function.as_str(), "Some" | "Ok") => args.first(),
        Expr::Written(parts) => match parts.as_slice() {
            [Ok(before), Err(inside), Ok(after)] if after == ")" => {
                matches!(before.as_str(), "crn::shared(" | "crn::own::shared(").then_some(inside)
            }
            _ => None,
        },
        _ => None,
    }
}

/// What a value does, with all that is in it.
pub fn does(value: &Expr) -> Does {
    does_when(value, When::Early)
}

/// The same at another time.
pub fn does_when(value: &Expr, when: When) -> Does {
    let parts = match when {
        When::Early => value.parts(),
        When::Late => parts(value),
    };
    let Some(parts) = parts else { return Does::Acts };
    let inside = parts.into_iter().map(|part| does_when(part, when)).max();
    inside.unwrap_or(Does::Nothing).max(itself(value, when))
}

/// What a value does besides its parts.
pub fn itself(value: &Expr, when: When) -> Does {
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
            "borrow" | "read_cell" => Does::Looks,
            _ => Does::Acts,
        },
        Expr::Call { function, .. } if function == "Some" => Does::Names,
        Expr::Call { function, .. } if function.ends_with("Ref::from") => Does::Names,
        _ if when == When::Late && is_only_made(value) => Does::Names,

        Expr::Help { helper, .. } if is_quiet_helper(*helper) => Does::Names,
        Expr::Help { helper: Helper::BoolText, .. } if when == When::Late => Does::Names,
        Expr::Help { .. } => Does::Acts,
        Expr::Name(text) if is_constant(text) => Does::Nothing,
        Expr::Name(text) => of_code(text),
        Expr::Written(parts) => of_text(parts),
        Expr::BorrowMut(_) => Does::Acts,
        Expr::Call { .. } | Expr::Invoke { .. } | Expr::HelpAs { .. } => Does::Acts,
        Expr::Await(_) | Expr::Try(_) | Expr::Return(_) => Does::Acts,
        Expr::Format { prints: true, .. } => Does::Acts,
        _ => Does::Names,
    }
}

/// Whether this only makes something new of what is in it.
fn is_only_made(value: &Expr) -> bool {
    let is_handle = matches!(value, Expr::Call { function, .. } if function.ends_with("Ref::from"));
    is_handle || wrapped(value).is_some() || is_function(value)
}

/// Whether this is the name of a constant, which is always the same.
fn is_constant(text: &str) -> bool {
    let last = text.rsplit("::").next().unwrap_or(text);
    let is_letter = |one: char| one.is_ascii_uppercase() || one.is_ascii_digit() || one == '_';
    last.starts_with(|one: char| one.is_ascii_uppercase()) && last.chars().all(is_letter)
}

/// What `form` itself writes around the rows of `contracts`, and changes nothing either.
const QUIET: [&str; 23] = [
    "Some",
    "all",
    "any",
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
    "get",
    "iter",
    "join",
    "keys",
    "len",
    "map",
    "to_owned",
    "to_vec",
    "unwrap_or",
    "values",
];

/// The same for the helpers behind a word of a row, such as `{slice}`.
const QUIET_HELPERS: [Helper; 13] = [
    Helper::CharAt,
    Helper::Cut,
    Helper::Entry,
    Helper::Exact,
    Helper::First,
    Helper::Fixed,
    Helper::FloatText,
    Helper::Grouped,
    Helper::IntDivide,
    Helper::IntPower,
    Helper::Item,
    Helper::Slice,
    Helper::TextSlice,
];

/// Whether a helper changes nothing. What the rows call is known by them.
fn is_quiet_helper(helper: Helper) -> bool {
    QUIET_HELPERS.contains(&helper) || is_quiet(&format!("crn::{}", helper.name()))
}

/// What Rust that is written out does.
fn of_text(parts: &[Result<String, Expr>]) -> Does {
    let texts = parts.iter().filter_map(|part| part.as_ref().ok());
    texts.map(|text| of_code(text)).max().unwrap_or(Does::Names)
}

/// What a piece of Rust does, by the names of what it calls.
fn of_code(text: &str) -> Does {
    let is_known = |name: &str| {
        // A sum that may stop keeps a line and a name of its own.
        if name == "at" {
            return false;
        }

        let helper = name.strip_prefix("crn::").and_then(Helper::named);
        is_quiet(name) || QUIET.contains(&name) || helper.is_some_and(is_quiet_helper)
    };
    // A macro may write something, whatever its name is.
    let is_loud = text.contains("!(") || called(text).any(|name| !is_known(name));
    match (is_loud || text.contains("=> {") || text.contains("&mut "), text.contains("borrow(")) {
        (true, _) => Does::Acts,
        (_, true) => Does::Looks,
        _ => Does::Names,
    }
}

/// Whether working out a value may stop the program.
pub fn may_stop(value: &Expr) -> bool {
    may_stop_when(value, When::Early)
}

/// The same at another time.
pub fn may_stop_when(value: &Expr, when: When) -> bool {
    let is_quiet = match (value, when) {
        (Expr::Call { function, .. }, _) if function == "Some" => true,
        (_, When::Early) => false,
        (Expr::Help { helper, .. }, _) => matches!(helper, Helper::BoolText | Helper::FloatText),
        _ => is_only_made(value),
    };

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

    let stops = |part: &Expr| may_stop_when(part, when);
    (itself && !is_quiet) || parts(value).is_none_or(|parts| parts.into_iter().any(stops))
}

/// Whether a method opens a thing to change it.
pub fn is_opening(name: &str) -> bool {
    matches!(name, "borrow_mut" | "write_cell")
}

/// Whether this opens something to change it, itself or by asking for what may move.
fn is_changed(value: &Expr) -> bool {
    match value {
        Expr::Method { name, .. } => is_opening(name),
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
    let is_look =
        matches!(value, Expr::Method { name, .. } if name == "borrow" || name == "read_cell");
    let is_open = is_changed(value) || is_look;
    is_open || parts(value).is_none_or(|parts| parts.into_iter().any(holds))
}

/// Whether a value changes something that is behind a pointer.
pub fn changes(value: &Expr) -> bool {
    let is_open = is_changed(value);
    is_open || parts(value).is_none_or(|parts| parts.into_iter().any(changes))
}

/// The same, where what a closure opens is closed again when that returns.
pub fn opens_to_change(value: &Expr) -> bool {
    let opens = || parts(value).is_none_or(|parts| parts.into_iter().any(opens_to_change));
    is_changed(value) || !matches!(value, Expr::Closure { .. }) && opens()
}
