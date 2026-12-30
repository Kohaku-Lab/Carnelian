//! Declarations that must change together, including overrides and their keyword parameters.

use std::collections::BTreeSet;

use crate::layout::{method_name, name, type_name};
use crate::program::Role;
use crate::serve::index::declarations::Symbol;
use crate::serve::index::files::{Index, Page};
use crate::serve::index::lookup::Target;
use crate::serve::index::typed::Local;
use crate::source::Span;
use crate::syntax::tree::Name;

/// A declaration is identified by its source file and name offset.
pub(super) type Site = (String, usize);

/// The declaration sites of one source name and the functions that accept it as a keyword.
pub(super) struct Family {
    pub old: String,
    pub sites: BTreeSet<Site>,
    pub keyword: bool,
    rust: fn(&str) -> String,
}

/// The owner of a field or method, if it has one.
pub(super) fn owner<'a>(page: &'a Page, symbol: &Symbol) -> Option<&'a Symbol> {
    page.symbols.iter().find(|s| s.members.iter().any(|m| m.name.span == symbol.name.span))
}

impl Page {
    /// The declaration of the function that binds a parameter.
    pub(super) fn function_of(&self, var: &Local) -> Option<&Symbol> {
        self.symbols
            .iter()
            .flat_map(|s| std::iter::once(s).chain(&s.members))
            .find(|f| f.arguments.iter().any(|p| p.span == var.name.span))
    }
}

impl Family {
    /// Collect a declaration and every implementation of the same method.
    pub fn new(index: &Index, page: &Page, target: Target<'_>) -> Result<Self, String> {
        let (page, item, param) = match target {
            Target::Local(var) if matches!(var.role, Role::Param(_)) => {
                let function =
                    page.function_of(var).ok_or("Cannot identify the parameter's function.")?;
                (page, function, Some(&var.name))
            }
            Target::Item(source, item) => (source, item, None),
            _ => return Err("This binding has no editable declaration.".into()),
        };

        let old = &param.unwrap_or(&item.name).text;
        if !matches!(item.kind, 5 | 6 | 8 | 12 | 23)
            || old.starts_with("__")
            || matches!(old.as_str(), "self" | "cls")
            || (item.kind == 12 && param.is_none() && old == "main")
        {
            return Err(format!("`{old}` is not an ordinary function, class, field or parameter."));
        }

        let mut family = Self {
            old: old.clone(),
            sites: BTreeSet::new(),
            keyword: param.is_some() || item.kind == 8,
            rust: match item.kind {
                _ if param.is_some() => name,
                5 | 23 => type_name,
                6 => method_name,
                _ => name,
            },
        };

        let chain = index.overrides(page, item);
        for (source, method) in chain {
            family.include(source, method, param)?;
        }
        Ok(family)
    }

    /// Include the declaration, or its matching parameter, unless it crosses a public boundary.
    fn include(&mut self, page: &Page, item: &Symbol, param: Option<&Name>) -> Result<(), String> {
        let public = owner(page, item).unwrap_or(item);
        if page.exports.contains(&public.name.text) {
            return Err(format!("`{}` is exported to Python.", public.name.text));
        }
        if public.contract {
            return Err("A trait can have implementations outside this workspace.".into());
        }

        let name = if let Some(param) = param {
            item.arguments
                .iter()
                .find(|one| one.text == param.text)
                .ok_or("The overrides use different parameter names.")?
        } else {
            &item.name
        };
        self.sites.insert((page.uri.clone(), name.span.start));
        Ok(())
    }

    /// Both spellings of a name that might be used in hand-written Rust.
    pub fn rust_names(&self, new: &str) -> BTreeSet<String> {
        let mut names = BTreeSet::new();
        for word in [self.old.as_str(), new].into_iter().filter(|s| !s.is_empty()) {
            names.insert(word.to_owned());
            names.insert((self.rust)(word).trim_start_matches("r#").to_owned());
        }
        names
    }

    /// Whether an occurrence resolves to a declaration in this family.
    pub fn contains(&self, page: &Page, span: Span) -> bool {
        self.sites.contains(&(page.uri.clone(), span.start))
    }
}

impl Index {
    /// Follow both directions of the override relation, including sibling subclasses.
    fn overrides<'a>(&'a self, source: &'a Page, item: &'a Symbol) -> Vec<(&'a Page, &'a Symbol)> {
        let mut found = vec![(source, item)];
        if item.kind != 6 || item.name.text == "__init__" {
            return found;
        }
        let mut seen = BTreeSet::from([(source.uri.as_str(), item.name.span.start)]);

        loop {
            let before = seen.len();
            for page in self.pages.values().filter(|page| page.uri.starts_with("file:")) {
                for class in page.symbols.iter().filter(|one| !one.bases.is_empty()) {
                    let methods = self.members_of(page, &class.name.text);
                    let same = methods
                        .iter()
                        .filter(|(_, m)| m.kind == 6 && m.name.text == item.name.text);

                    let site = |p: &'a Page, m: &Symbol| (p.uri.as_str(), m.name.span.start);
                    if !same.clone().any(|(p, m)| seen.contains(&site(p, m))) {
                        continue;
                    }

                    for &(p, m) in same {
                        if seen.insert(site(p, m)) {
                            found.push((p, m));
                        }
                    }
                }
            }
            if seen.len() == before {
                return found;
            }
        }
    }
}
