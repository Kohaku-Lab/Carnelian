//! A module: first what each function takes and gives, then what is in them.

use crate::check::checker::{Checker, Head};
use crate::diagnostics::Diagnostic;
use crate::program::Program;
use crate::syntax::tree;

/// The program of a tree, and everything that is wrong with it. It is whole only when nothing is.
pub fn check(module: &tree::Module) -> (Program, Vec<Diagnostic>) {
    let mut checker = Checker::new();

    // What a call can find.
    let heads: Vec<Head> = module.functions.iter().map(|one| checker.head(one)).collect();

    // What is in the functions.
    let functions = module
        .functions
        .iter()
        .zip(heads)
        .map(|(function, head)| checker.function(function, head))
        .collect();

    checker.found.sort_by_key(|one| one.span.start);
    (Program { functions }, checker.found)
}
