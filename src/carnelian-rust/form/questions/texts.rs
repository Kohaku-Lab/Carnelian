//! Which functions and methods give a text of their own, and not one that somebody else has.

use std::collections::HashMap;

use crate::form::plain::Plain;
use crate::form::rust::{printed, Expr};
use crate::layout::{self, method_name};
use crate::types::Type;

/// Modules that the program has no function in.
const OTHERS: [&str; 3] = ["crn::", "std::", "carnelian_std::"];

/// Those of a function whose lines are written, by whether they give one. Several with the same name have to agree.
#[derive(Clone, Debug, Default)]
pub struct Texts {
    /// The functions and methods of the program, by their names alone.
    own: HashMap<String, bool>,
    /// The functions of crates by their paths, and the methods with a dot before the name.
    of_crates: HashMap<String, bool>,
}

impl Texts {
    /// What the program and the crates say of them.
    pub fn new(plain: &Plain<'_>) -> Self {
        let mut made = Self { own: HashMap::new(), of_crates: plain.told.texts.clone() };
        for (one, class) in plain.program.all_functions() {
            let name = match class {
                Some(_) => method_name(&one.name),
                None => layout::name(&one.name),
            };
            let is_plain = one.lent.is_none() && !one.yields && !one.is_async;
            agree(&mut made.own, name, is_plain && one.gives == Type::Str);
        }
        made
    }

    /// Whether a value is a call of one of them.
    pub fn gives(&self, value: &Expr) -> bool {
        match value {
            Expr::Call { function, .. } => match self.of_crates.get(function) {
                Some(is_text) => *is_text,
                None if OTHERS.iter().any(|other| function.starts_with(other)) => false,
                None => {
                    let name = function.rsplit("::").next().unwrap_or(function);
                    self.own.get(name) == Some(&true)
                }
            },

            Expr::Method { name, .. } => {
                let name = printed(name);
                let found = [self.own.get(name), self.of_crates.get(&format!(".{name}"))];
                let mut found = found.into_iter().flatten().peekable();
                found.peek().is_some() && found.all(|is_text| *is_text)
            }
            _ => false,
        }
    }
}

/// Notes whether something gives a text of its own, as far as all with its name do.
pub fn agree(all: &mut HashMap<String, bool>, name: String, is_text: bool) {
    *all.entry(name).or_insert(true) &= is_text;
}
