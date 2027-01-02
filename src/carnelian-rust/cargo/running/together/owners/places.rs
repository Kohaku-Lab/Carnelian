//! In which file something stands that several of them use: one that is compiled whenever they are.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::cargo::running::together::exceptions::Together;
use crate::cargo::running::together::paths::relative;
use crate::diagnostics::{Diagnostic, Kind};
use crate::source::Span;

/// Which files meet, and which are there whenever another one is. Without any files it says nothing of where
/// something stands.
#[derive(Default)]
pub struct Places {
    /// For each file the others that it takes names from, however far away, and itself.
    needs: BTreeMap<PathBuf, BTreeSet<PathBuf>>,
    /// For each file the others that are always compiled with it.
    certain: BTreeMap<PathBuf, BTreeSet<PathBuf>>,
}

impl Places {
    /// Finds that out from what each file takes names from, and from those that are written to one file of Rust.
    pub fn of(uses: BTreeMap<PathBuf, BTreeSet<PathBuf>>, together: &Together) -> Self {
        let used = |file: &PathBuf| uses.get(file).cloned().unwrap_or_default();
        let near = |file: &PathBuf| {
            let others = together.get(file).into_iter().flatten().cloned();
            used(file).into_iter().chain(others).collect()
        };

        let needs = uses.keys().map(|file| (file.clone(), reached(file, &used)));
        let certain = uses.keys().map(|file| (file.clone(), reached(file, &near)));
        Self { needs: needs.collect(), certain: certain.collect() }
    }

    /// All files that it knows.
    pub fn files(&self) -> BTreeSet<PathBuf> {
        self.certain.keys().cloned().collect()
    }

    /// Where something stands for the file at `here`, which is one of its `users`. Two of them meet where one file
    /// needs both, and then have the same. It stands where all that meet find it, or else in the first of them: the
    /// file that needs both brings that along.
    pub fn owner(&self, here: &Path, users: &BTreeSet<PathBuf>) -> Option<PathBuf> {
        if self.certain.is_empty() {
            return None;
        }

        let met = self.met(here, users);
        let all = met.iter().find(|one| met.iter().all(|user| self.finds(user, one)));
        all.or(met.first()).cloned()
    }

    /// The path in Rust to what the file at `here` takes from the one at `there`. Nothing may lead to a file that it
    /// does not find, unless a file that needs both brings that along.
    pub fn path(&self, here: &Path, there: &Path) -> Result<String, Vec<Diagnostic>> {
        let is_known = self.certain.is_empty() || self.finds(here, there);
        if is_known || self.met(here, &self.files()).contains(there) {
            return Ok(relative(here, there));
        }

        let name =
            |path: &Path| path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let (here, there) = (name(here), name(there));
        let message = format!("`{here}` cannot find `{there}` in Rust; this is a bug in Carnelian");
        Err(vec![Diagnostic::new(Kind::Error, Span::default(), message)])
    }

    /// Those of `users` that meet the file at `here`, itself too: one file needs both, or each of them meets another.
    fn met(&self, here: &Path, users: &BTreeSet<PathBuf>) -> BTreeSet<PathBuf> {
        let near = |file: &PathBuf| {
            let both = self.needs.values().filter(|all| all.contains(file));
            both.flatten().filter(|one| users.contains(*one)).cloned().collect()
        };
        reached(here, &near)
    }

    /// Whether a file is always compiled with the one at `here`.
    fn finds(&self, here: &Path, one: &Path) -> bool {
        here == one || self.certain.get(here).is_some_and(|all| all.contains(one))
    }
}

/// Every file that some steps lead to, with the first one.
fn reached(first: &Path, near: &dyn Fn(&PathBuf) -> BTreeSet<PathBuf>) -> BTreeSet<PathBuf> {
    let (mut found, mut open) = (BTreeSet::from([first.to_owned()]), vec![first.to_owned()]);
    while let Some(file) = open.pop() {
        for next in near(&file) {
            if found.insert(next.clone()) {
                open.push(next);
            }
        }
    }
    found
}
