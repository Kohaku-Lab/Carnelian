//! Which classes are errors, and which errors a function may raise.

use crate::check::checker::Checker;
use crate::diagnostics::{Diagnostic, Kind};
use crate::source::Span;
use crate::syntax::tree::{Item, Name, TypeName};
use crate::types::builtins::{ERRORS, PYTHON_ERRORS};
use crate::types::rust::error_name;
use crate::types::short;

/// The class that every error is a kind of.
const BASE: &str = "Exception";

impl Checker {
    /// Whether a class with these bases is an error.
    pub fn is_error(&self, bases: &[TypeName]) -> bool {
        bases.iter().any(|base| base.name.text == BASE)
    }

    /// The error of Python with this name, unless the program has something of its own that is called so.
    pub fn python_error(&self, name: &str) -> Option<&'static str> {
        self.python_names.iter().copied().find(|one| *one == name)
    }

    /// Notes which errors of Python go by their names in this file, and the classes that are a kind of one.
    pub fn errors_of_python(&mut self, items: &[Item]) {
        let is_taken = |name: &str| {
            let is_near = self.near.contains_key(name) || self.traits.contains_key(name);
            is_near
                || self.taken.contains_key(name)
                || items.iter().any(|one| named(one) == Some(name))
        };
        self.python_names = PYTHON_ERRORS.into_iter().filter(|name| !is_taken(name)).collect();

        for item in items {
            let Item::Class(one) = item else { continue };
            let above = one.bases.iter().find_map(|base| self.python_error(&base.name.text));
            self.above_errors.extend(above.map(|above| (one.name.text.clone(), above)));
        }
    }

    /// The error of Python that this one is a kind of, which one above it may say.
    pub fn kind_in_python(&self, error: &str) -> Option<&'static str> {
        if error == "ParseError" {
            return Some("ValueError");
        }
        let mut line = std::iter::once(error).chain(self.classes_above(error).map(String::as_str));
        line.find_map(|one| {
            let far = || self.heads.get(one).and_then(|head| head.above);
            self.above_errors.get(one).copied().or_else(far)
        })
    }

    /// Notes the classes that are errors because one above them is, in whatever order they stand.
    pub fn errors_below(&mut self, items: &[Item]) {
        self.errors.extend(self.above_errors.keys().cloned());
        loop {
            let is_below = |base: &TypeName| self.errors.contains(&self.full(&base.name.text));
            let more = items.iter().filter_map(|item| match item {
                Item::Class(one) if one.bases.iter().any(is_below) => Some(&one.name.text),
                _ => None,
            });

            let more: Vec<String> =
                more.filter(|name| !self.errors.contains(*name)).cloned().collect();
            if more.is_empty() {
                return;
            }
            self.errors.extend(more);
        }
    }

    /// Whether `error` is one of those that `declared` stands for: this one, or a kind of it.
    pub fn covers(&self, declared: &str, error: &str) -> bool {
        self.is_kind_of(error, declared)
    }

    /// Whether what stands for one of these may be the other one as well.
    pub fn may_meet(&self, one: &str, other: &str) -> bool {
        self.covers(one, other) || self.covers(other, one)
    }

    /// Notes that an error goes by the name of one above it, or is told apart there.
    pub fn error_by(&mut self, below: &str, above: &str) {
        if below == above {
            return;
        }
        let line = self.classes_above(below).take_while(|one| *one != above).cloned();
        let line: Vec<String> = line.chain([above.to_owned()]).collect();
        self.kinds.asked.used.extend(line);
    }

    /// Says that one of two errors in the head of a function stands for the other one, too.
    fn raised_twice(&mut self, name: &Name, one: &str, other: &str) {
        let (above, below) = if self.covers(one, other) { (one, other) } else { (other, one) };
        let message = format!("`{}` already includes `{}`", short(above), short(below));
        let write = format!("raise {}", short(above));
        self.wrong_type(name.span, message, "say it once", write);
    }

    /// The errors a function says it may raise.
    pub fn raised(&mut self, written: &[Name]) -> Vec<String> {
        let mut raises: Vec<String> = Vec::new();

        for name in written {
            let full = self.full(&name.text);
            if raises.contains(&full) {
                let message = format!("`{}` is there twice", name.text);
                self.wrong(Kind::Name, name.span, message);
                continue;
            }

            let other = raises.iter().find(|one| self.may_meet(one, &full));
            if let Some(other) = other.cloned() {
                self.raised_twice(name, &full, &other);
            } else if self.is_known_error(name) {
                raises.push(full);
            }
        }

        raises
    }

    /// The single type a callback gives on failure, shared by all equal sets in this file.
    pub fn callback_failure(&mut self, errors: &[String], span: Span) -> Option<String> {
        self.named_failure(errors, span, None)
    }

    /// The same type, under the name that a function with a `yield` gives it.
    pub fn named_failure(
        &mut self,
        errors: &[String],
        span: Span,
        producer: Option<&str>,
    ) -> Option<String> {
        let mut key = errors.to_vec();
        key.sort();
        if let Some((name, _)) = self.callback_errors.get(&key) {
            return Some(name.clone());
        }

        let name = match errors {
            [] => return None,
            [error] => {
                let built = crate::types::builtins::error_path(error);
                return Some(built.or_else(|| self.taken_type(error)).unwrap_or(error).to_owned());
            }
            _ => {
                let mut name = match producer {
                    Some(name) => error_name(name, None),
                    None => format!("CallbackErrors{}", self.callback_errors.len() + 1),
                };

                while self.classes.contains(&name)
                    || self.enums.contains_key(&name)
                    || self.written_types.contains_key(&name)
                    || self.traits.contains_key(&name)
                    || self.callback_errors.values().any(|(used, _)| *used == name)
                {
                    name.push('_');
                }
                name
            }
        };

        self.callback_errors.insert(key, (name.clone(), span));
        Some(name)
    }

    /// Whether a name is that of an error.
    pub fn is_error_name(&self, name: &str) -> bool {
        let is_own = self.errors.contains(&self.full(name)) || self.is_taken_error(name);
        is_own || ERRORS.contains(&name)
    }

    /// The same. If it is none, that is said.
    pub fn is_known_error(&mut self, name: &Name) -> bool {
        let full = self.full(&name.text);
        if self.is_error_name(&name.text) {
            return true;
        }

        if self.missing_import(&name.text) {
            return false;
        }
        if let Some(above) = self.python_error(&name.text) {
            self.only_above(name.span, above, None);
            return false;
        }

        if self.classes.contains(&full) {
            let message = format!("`{}` is no error, and only an error is raised", name.text);
            let write = format!("class {}({BASE}):", name.text);
            self.wrong_type(name.span, message, "make it one", write);
        } else {
            let known: Vec<String> = self.errors.iter().map(|one| short(one).to_owned()).collect();
            let names = known.iter().map(String::as_str).chain(ERRORS);
            let message = format!("there is no error `{}`", name.text);
            self.unknown(name.span, message, &name.text, names);
        }
        false
    }

    /// A call of an error base that does not have its own constructor.
    pub fn called_error_base(&mut self, name: &str, callee: Span, call: Span) -> bool {
        let Some(above) = self.python_error(name) else { return false };
        let given = self.own_source.text.get(callee.end..call.end).map(str::to_owned);
        self.only_above(call, above, given.as_deref());
        true
    }

    /// Says that an error of Python only stands above one of the program, which `made` would make.
    pub fn only_above(&mut self, span: Span, above: &str, made: Option<&str>) {
        let own = above.replace("Error", "");
        let message =
            format!("`{above}` is one of Python, and an error of your own can be a kind of it");
        let wrong = Diagnostic::new(Kind::Error, span, message);
        let wrong = wrong.or("make one", format!("class Bad{own}({above}):"));

        let raised = format!("raise Bad{own}{}", made.unwrap_or_default());
        self.found.push(wrong.or("and use that", raised));
    }
}

/// The name that a file gives something.
fn named(item: &Item) -> Option<&str> {
    let name = match item {
        Item::Class(one) => &one.name,
        Item::Enum(one) => &one.name,
        Item::Function(one) => &one.name,
        Item::Const(one) => &one.name,
        Item::Alias(one) => &one.name,
        Item::Trait(one) => &one.name,
        Item::Implement(_) => return None,
    };
    Some(&name.text)
}
