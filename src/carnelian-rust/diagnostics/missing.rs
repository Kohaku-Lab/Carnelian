//! A limitation of the compiler, or a failure to write something it should understand.

use crate::diagnostics::{Diagnostic, Kind};
use crate::source::Span;

/// A missing translation at the user's expression, with an alternative when there is one.
pub fn missing(what: &str, span: Span) -> Diagnostic {
    let text = match limitation(what) {
        Some((action, help)) => format!("Carnelian cannot yet {action}; {help}"),
        None => "Carnelian could not compile this expression; this is a bug in Carnelian".into(),
    };
    Diagnostic::new(Kind::Error, span, text)
}

/// A limitation a programmer can work around, rather than a broken compiler invariant.
fn limitation(what: &str) -> Option<(&'static str, &'static str)> {
    Some(match what {
        "a tuple with `own` parts under a name" => (
            "return an existing tuple with `own` items",
            "return the items directly, for example `return first, second`",
        ),
        "reassigning a local function with late-bound inputs" => (
            "reassign a local function that uses a changing variable",
            "pass the changing value as an argument instead",
        ),

        "borrowing a Rust slice with a different element type" => (
            "lend a list to Rust when its items need converting",
            "make a list of the expected item type first",
        ),
        "copying a non-Clone item into a Rust vector" => (
            "copy these items into a Rust vector",
            "use a Rust function that takes a slice instead",
        ),

        "a fallible Rust value containing a loan" | "keeping a non-Clone borrowed Rust result" => {
            ("keep this borrowed Rust result", "return an owned value from Rust instead")
        }
        "a callback returned by a Rust crate" => (
            "use a function returned by a Rust crate",
            "call that function in Rust and return its result instead",
        ),
        "a fallible iterator item as an argument" => {
            ("pass an iterator of results to Rust here", "handle the errors in a loop first")
        }

        "a name further in"
        | "a name for such a part"
        | "a place further in"
        | "a new value further in" => {
            ("use this nested location directly", "give the containing object a name first")
        }

        "this with things that stand right in a list" => {
            ("copy a list of `own` items this way", "use `clone` to make an independent copy")
        }
        "reversed of this" => {
            ("reverse this sequence directly", "make a list first with `list(...)`")
        }

        _ => return None,
    })
}
