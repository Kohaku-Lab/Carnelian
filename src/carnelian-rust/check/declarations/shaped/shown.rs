//! What the `export` lines show to Python.

use std::collections::HashSet;

use crate::check::checker::Checker;
use crate::diagnostics::Kind;
use crate::program::is_public;
use crate::stdlib::python_exception;
use crate::syntax::tree::{Export, Item, Name};

/// Notes at each declaration whether an `export` line names it.
pub fn shown(checker: &mut Checker, items: &mut [Item], exports: &[Export]) {
    let all = exports.last().into_iter().flat_map(|one| &one.names);
    checker.shown = all.map(|name| name.text.clone()).collect();

    let mut seen = HashSet::new();
    for export in exports {
        for name in &export.names {
            if !seen.insert(name.text.as_str()) {
                let message = format!("`{}` is there already", name.text);
                checker.wrong(Kind::Name, name.span, message);
                continue;
            }

            let is_it = |item: &&mut Item| {
                !matches!(item, Item::Implement(_)) && item.name().text == name.text
            };

            match items.iter_mut().find(is_it) {
                Some(Item::Class(one)) => {
                    (one.exported, one.releases) = (Some(name.clone()), export.releases);
                }
                Some(Item::Function(one)) => {
                    (one.exported, one.releases) = (Some(name.clone()), export.releases);
                }
                Some(Item::Enum(one)) => one.exported = Some(name.clone()),

                found => {
                    let is_there = found.is_some();
                    checker.cannot_show(name, is_there, items);
                }
            }
        }
    }
}

impl Checker {
    /// Says why a name in an `export` line is nothing for Python. It `is_there` as something else.
    fn cannot_show(&mut self, name: &Name, is_there: bool, items: &[Item]) {
        if is_there {
            let message =
                format!("Python gets functions, classes and enums, and `{}` is none", name.text);
            return self.wrong(Kind::Type, name.span, message);
        }

        let full = self.full(&name.text);
        if let Some(exception) = python_exception(&full).filter(|_| self.errors.contains(&full)) {
            let message = format!("Python catches `{}` as `{exception}`", name.text);
            return self.wrong(
                Kind::Name,
                name.span,
                format!("{message}; remove it from `export`"),
            );
        }

        if self.taken.contains_key(&name.text) {
            let message = format!(
                "`{}` comes from somewhere else, and only its own file can show it",
                name.text
            );
            return self.wrong(Kind::Name, name.span, message);
        }

        let known = items
            .iter()
            .filter(|item| matches!(item, Item::Class(_) | Item::Function(_) | Item::Enum(_)));
        let known: Vec<String> = known.map(|item| item.name().text.clone()).collect();
        let message = format!("there is no `{}` in this file", name.text);
        self.unknown(name.span, message, &name.text, known.iter().map(String::as_str));
    }

    /// Whether an `export` line shows the declaration `name`.
    pub fn is_shown_to_python(&mut self, exported: Option<&Name>, name: &Name) -> bool {
        if let Some(shown) = exported.filter(|_| !is_public(&name.text)) {
            let public = name.text.trim_start_matches('_');
            let message = format!("`{}` stays in its file, and this shows it", name.text);
            self.wrong(Kind::Name, shown.span, format!("{message}; a public name is `{public}`"));
        }
        exported.is_some()
    }
}
