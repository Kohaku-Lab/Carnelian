//! Blueprints of classes exported so classes in other files can inherit from them.

mod move_tree;
mod names;
mod qualify;
mod respan;

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::check::checker::Checker;
use crate::source::SourceFile;
use crate::syntax::tree::Class;
use crate::types::short;

pub use move_tree::moved_blueprint;
pub use qualify::blueprint;
pub use respan::{renumber_merged, shift_class, without_near_paths};

/// Prefix for names declared in the defining file before another file moves them.
pub const OWN: &str = "self::";

/// Prefix for built-in functions and types so a subclass file cannot shadow them.
pub const BUILTIN: &str = "builtin::";

/// Strips any `builtin::` prefix from a name.
pub fn bare_builtin(name: &str) -> &str {
    name.strip_prefix(BUILTIN).unwrap_or(name)
}

/// A class ready to be flattened into a subclass in another file.
#[derive(Clone)]
pub struct Blueprint {
    /// The pre-flattened class with non-local references qualified.
    pub class: Class,
    /// Original source file where this class was defined.
    pub source: Arc<SourceFile>,
    /// Methods that cannot be copied into another file, and why.
    pub blocked: BTreeMap<String, String>,
    /// Field defaults, field types, or base traits that cannot cross files, and why.
    pub blocked_defaults: BTreeMap<String, String>,
}

/// Reports fields, field defaults, or traits of foreign ancestors that cannot cross files.
pub fn check_blocked_fields(checker: &mut Checker, class: &Class, line: &[&Class]) {
    let errors: Vec<_> = line
        .iter()
        .filter_map(|one| Some((short(&one.name.text), checker.blueprints.get(&one.name.text)?)))
        .flat_map(|(parent, bp)| bp.blocked_defaults.values().map(move |why| (parent, why.clone())))
        .collect();

    for (parent, why) in errors {
        let message =
            format!("`{}` cannot inherit from `{parent}` because it {why}", class.name.text);
        let write = format!("{}: {parent}", parent.to_lowercase());
        checker.wrong_type(class.name.span, message, "have one, and call it", write);
    }
}

impl Checker {
    /// Why a method of a class in another file cannot be copied into this one, if it cannot.
    pub fn blocked(&self, class: &str, method: &str) -> Option<String> {
        self.blueprints.get(class)?.blocked.get(method).cloned()
    }
}

/// Reports when an inherited method of a foreign ancestor cannot cross files.
pub fn is_blocked_method(checker: &mut Checker, class: &Class, one: &Class, method: &str) -> bool {
    let Some(why) = checker.blocked(&one.name.text, method) else {
        return false;
    };

    let parent = short(&one.name.text);
    let message =
        format!("`{}` cannot inherit `{method}` from `{parent}` because it {why}", class.name.text);
    checker.wrong_type(
        class.name.span,
        message,
        "override it here",
        format!("def {method}(self, ...):"),
    );
    true
}
