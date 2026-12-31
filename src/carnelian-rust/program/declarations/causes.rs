//! What the errors of a module are made of, and which of them stay on one thread.

use std::collections::{BTreeMap, BTreeSet};

/// The error type of a function and the variant for each error it can raise.
#[derive(Clone, Debug)]
pub struct Raised {
    pub ty: String,
    pub cases: Vec<(String, String)>,
}

/// The possible causes of each error and a witness for each thread-local error.
#[derive(Clone, Debug, Default)]
pub struct Causes {
    pub local: BTreeMap<String, String>,
    pub edges: BTreeMap<String, BTreeSet<String>>,
    pub portable: BTreeSet<String>,
}

impl Causes {
    /// Includes the causes of another module under the names used in this one.
    pub fn include(&mut self, other: &Self, name: impl Fn(&str) -> String) {
        for (error, reason) in &other.local {
            self.local.entry(name(error)).or_insert_with(|| reason.clone());
        }
        for (error, causes) in &other.edges {
            let known = self.edges.entry(name(error)).or_default();
            known.extend(causes.iter().map(|cause| name(cause)));
        }
        self.portable.extend(other.portable.iter().map(|error| name(error)));
    }

    /// Follows the cause chain until every error that may hold a local value is known.
    pub fn settle(&mut self) {
        loop {
            let before = self.local.len();
            for (name, causes) in &self.edges {
                if self.local.contains_key(name) {
                    continue;
                }
                if let Some(path) = causes.iter().find_map(|one| self.local.get(one)) {
                    self.local.insert(name.clone(), format!("{name}.cause -> {path}"));
                }
            }

            if before == self.local.len() {
                break;
            }
        }
    }
}
