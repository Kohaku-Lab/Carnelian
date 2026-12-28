//! The Rust type of what a function raises.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{ErrorSet, Helper};
use crate::lower::names::type_name;
use crate::program::{is_public, Function};

/// The Rust type of an error.
pub fn error_type(error: &str) -> String {
    match error {
        "IoError" => "std::io::Error".to_owned(),
        "ParseError" => "ParseError".to_owned(),
        _ => type_name(error),
    }
}

/// The type a function gives its errors in: the error itself, or one of its own for several.
pub fn raised_type(function: &str, raises: &[String]) -> Option<String> {
    match raises {
        [] => None,
        [error] => Some(error_type(error)),
        _ => Some(set_name(function)),
    }
}

/// `LoadPortError` for `load_port`, and `ShopAddError` for `Shop.add`.
fn set_name(function: &str) -> String {
    let words = function.split(['_', '.']).map(|word| {
        let mut letters = word.chars();
        letters.next().map_or(String::new(), |first| {
            first.to_uppercase().collect::<String>() + letters.as_str()
        })
    });

    words.collect::<String>() + "Error"
}

/// The name of a function, with that of the class it belongs to.
pub fn full_name(function: &str, class: Option<&str>) -> String {
    match class {
        Some(class) => format!("{class}.{function}"),
        None => function.to_owned(),
    }
}

impl Lowerer<'_> {
    /// The type for the errors of a function that raises several.
    pub fn error_set(&self, function: &Function, class: Option<&str>) -> Option<ErrorSet> {
        if function.raises.len() < 2 {
            return None;
        }

        let name = set_name(&full_name(&function.name, class));
        let errors = function.raises.iter().map(|error| (type_name(error), error_type(error)));
        let from = self.conversions.iter().filter(|(_, to)| *to == name);
        let from = from.map(|((from, raises), _)| {
            (set_name(from), raises.iter().map(|error| type_name(error)).collect())
        });

        Some(ErrorSet {
            public: is_public(&function.name) && class.is_none_or(is_public),
            name: name.clone(),
            errors: errors.collect(),
            from: from.collect(),
            span: function.span,
        })
    }

    /// Notes that the errors of `function` turn into those of the function at hand.
    pub fn converts(&mut self, function: &str, raises: &[String]) {
        let to = self.raises.clone().unwrap_or_default();

        if raises.len() > 1 && set_name(function) != to {
            self.conversions.insert(((function.to_owned(), raises.to_vec()), to));
        }
    }

    /// Notes a helper, and those it needs.
    pub fn needs(&mut self, helper: Helper) {
        if self.helpers.insert(helper) {
            helper.needs().iter().for_each(|one| self.needs(*one));
        }
    }
}
