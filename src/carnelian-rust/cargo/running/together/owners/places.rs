//! In which file something stands that several of them use: one that is compiled whenever they are.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::cargo::running::together::exceptions::Together;

/// Which files are there whenever another one is. Without any files it says nothing of where something stands.
#[derive(Default)]
pub struct Places {
    /// For each file the others that are always compiled with it.
    certain: BTreeMap<PathBuf, BTreeSet<PathBuf>>,
}

impl Places {
    /// Finds that out from what each file takes names from, and from those that are written to one file of Rust.
    pub fn of(uses: BTreeMap<PathBuf, BTreeSet<PathBuf>>, together: &Together) -> Self {
        let near = |file: &PathBuf| {
            let used = uses.get(file).into_iter().flatten();
            used.chain(together.get(file).into_iter().flatten()).cloned().collect()
        };
        let certain = uses.keys().map(|file| (file.clone(), reached(file, &near)));
        Self { certain: certain.collect() }
    }

    /// All files that it knows.
    pub fn files(&self) -> BTreeSet<PathBuf> {
        self.certain.keys().cloned().collect()
    }

    /// Where something stands for the file at `here`, which is one of its `users`: where all of them find it that
    /// can meet each other, if there is such a file.
    pub fn owner(&self, here: &Path, users: &BTreeSet<PathBuf>) -> Option<PathBuf> {
        if self.certain.is_empty() {
            return None;
        }

        // Who uses two files brings them together.
        let near = |file: &PathBuf| {
            let users = self.certain.iter().filter(|(_, all)| all.contains(file));
            let users = users.map(|(user, _)| user.clone());
            users.chain(self.certain.get(file).into_iter().flatten().cloned()).collect()
        };
        let met = reached(here, &near);
        let users: Vec<&PathBuf> = users.iter().filter(|user| met.contains(*user)).collect();

        let finds = |user: &PathBuf, one: &PathBuf| {
            user == one || self.certain.get(user).is_some_and(|all| all.contains(one))
        };
        let all = users.iter().find(|one| users.iter().all(|user| finds(user, one)));
        all.or(users.first()).map(|one| (*one).clone())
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
