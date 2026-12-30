//! The Rust type of what a function raises.

use std::collections::{HashMap, HashSet};

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{ErrorSet, Expr, Helper};
use crate::lower::names::type_name;
use crate::program::{is_public, Function, Program};
use crate::types::short;

/// The error of the language that each file has a type of its own for.
pub const PARSE: &str = "ParseError";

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

/// The names of the types for the errors of each function that raises several. None of them is a name
/// that the program has already.
pub fn set_names(program: &Program) -> HashMap<String, String> {
    let mut taken: HashSet<String> =
        program.classes.iter().map(|class| type_name(&class.name)).collect();
    taken.extend(program.enums.iter().map(|one| type_name(&one.name)));
    taken.extend(program.traits.iter().map(|one| type_name(&one.name)));
    taken.extend(program.distinct.iter().map(|(name, _)| type_name(name)));
    let mut names = HashMap::new();

    for (function, class) in program.all_functions() {
        if function.raises.len() > 1 {
            let full = full_name(&function.name, class);
            if owner(program, function, class).is_some() {
                continue;
            }

            let mut set = set_name(&full);
            while !taken.insert(set.clone()) {
                set.push('s');
            }
            names.insert(full, set);
        }
    }

    // One that stands in place of another gives the same type.
    for (function, class) in program.all_functions().filter(|(one, _)| one.raises.len() > 1) {
        let Some(of) = owner(program, function, class) else {
            continue;
        };

        let wanted = function.above_of.as_deref().unwrap_or(&function.name);
        let above = full_name(wanted, Some(&of));
        let set = names.get(&above).or_else(|| program.sets.get(&above)).cloned();
        if let Some(set) = set {
            names.insert(full_name(&function.name, class), set);
        }
    }
    names
}

/// The trait, or the first class above, that says what a method raises.
fn owner(program: &Program, function: &Function, class: Option<&str>) -> Option<String> {
    if let Some(of) = &function.contract {
        return Some(of.clone()).filter(|of| Some(of.as_str()) != class);
    }

    let wanted = function.above_of.as_deref().unwrap_or(&function.name);
    let mut found = None;
    let mut here = class.map(str::to_owned);
    let classes = || program.classes.iter().chain(&program.others);

    while let Some(name) = here {
        let Some(class) = classes().find(|one| one.name.path == name) else {
            break;
        };
        here = class.parent.clone();

        let Some(above) =
            here.as_ref().and_then(|name| classes().find(|one| one.name.path == *name))
        else {
            break;
        };
        if above.methods.iter().any(|one| one.name == wanted) {
            found = Some(above.name.path.clone());
        }
    }
    found
}

/// The name of a function, with that of the class it belongs to.
pub fn full_name(function: &str, class: Option<&str>) -> String {
    match class {
        Some(class) => format!("{class}.{function}"),
        None => function.to_owned(),
    }
}

/// What an error is called among several.
pub fn case_name(error: &str) -> String {
    type_name(short(error))
}

impl Lowerer<'_> {
    /// The Rust type of an error.
    pub fn error_type(&self, error: &str) -> String {
        match error {
            "IoError" => "std::io::Error".to_owned(),
            "ParseError" => "ParseError".to_owned(),
            _ => self.imports.get(error).cloned().unwrap_or_else(|| type_name(error)),
        }
    }

    /// The type a function gives its errors in: the error itself, or one of its own for several.
    pub fn raised_type(&self, function: &str, raises: &[String]) -> Option<String> {
        match raises {
            [] => None,
            [error] => Some(self.error_type(error)),
            _ => self.sets.get(function).cloned(),
        }
    }

    /// The type for the errors of a function that raises several.
    pub fn error_set(&self, function: &Function, class: Option<&str>) -> Option<ErrorSet> {
        if function.raises.len() < 2 || self.is_of_another(function, class) {
            return None;
        }

        let name = self.sets[&full_name(&function.name, class)].clone();
        let errors = function.raises.iter().map(|error| (case_name(error), self.error_type(error)));
        let from = self.conversions.iter().filter(|(_, to)| *to == name);
        let from = from.map(|((from, raises), _)| {
            (self.sets[from].clone(), raises.iter().map(|error| case_name(error)).collect())
        });

        let parses = match function.raises.iter().any(|error| error == PARSE) {
            true => self.parses.iter().cloned().collect(),
            false => Vec::new(),
        };

        Some(ErrorSet {
            public: (is_public(&function.name) || is_special(&function.name))
                && class.is_none_or(is_public),
            name: name.clone(),
            errors: errors.collect(),
            parses,
            from: from.collect(),
            span: function.span,
        })
    }

    /// Whether the type for the errors of a method is that of a trait, or of a class above.
    fn is_of_another(&self, function: &Function, class: Option<&str>) -> bool {
        let own = set_name(&full_name(&function.name, class));
        let set = &self.sets[&full_name(&function.name, class)];
        set.trim_end_matches('s') != own.trim_end_matches('s')
    }

    /// Notes that the errors of `function` turn into those of the function at hand.
    pub fn converts(&mut self, function: &str, raises: &[String]) {
        let to = self.raises.clone().unwrap_or_default();

        if raises.len() > 1 && self.sets[function] != to {
            self.conversions.insert(((function.to_owned(), raises.to_vec()), to));
        }
    }

    /// Notes a helper, and those it needs.
    pub fn needs(&mut self, helper: Helper) {
        if self.helpers.insert(helper) {
            helper.needs().iter().for_each(|one| self.needs(*one));
            if self.helpers.contains(&Helper::ReprBigInt) && self.helpers.contains(&Helper::Shown) {
                self.helpers.insert(Helper::ShownBigInt);
            }
        }
    }

    /// A call of a helper, which the file then needs.
    pub fn help(&mut self, helper: Helper, args: Vec<Expr>) -> Expr {
        self.needs(helper);
        let args =
            args.into_iter().map(|arg| if helper.takes_any() { arg } else { arg.as_slice() });
        Expr::Help { helper, args: args.collect() }
    }
}

/// Whether a method has a name that the language gives a meaning.
pub fn is_special(name: &str) -> bool {
    name.starts_with("__") && name.ends_with("__")
}
