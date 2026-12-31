//! Methods of a class below that do more with what they get than the one above says.
//!
//! A file is checked by what the files that it uses say. Who calls the one above may get one from a file that he does
//! not know, so such files are checked once more, with what all of them do.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::cargo::running::together::families::{place, Families};
use crate::cargo::running::together::paths::{between, norm_path};
use crate::cargo::Crates;
use crate::check::moved;
use crate::diagnostics::{Diagnostic, Kind};
use crate::homes::{self, name_of, Below, Lends, Summaries};
use crate::program::{is_public, More, Program};
use crate::source::SourceFile;

/// A file of the project with nothing wrong in it by itself.
#[derive(Clone)]
pub struct Checked {
    pub path: PathBuf,
    pub file: SourceFile,
    pub program: Program,
    /// What its functions and those that it uses do with what they get.
    summaries: Summaries,
}

impl Checked {
    /// Checks a file.
    pub fn read(
        path: &Path,
        file: &SourceFile,
        crates: &mut Crates,
    ) -> Result<Self, Vec<Diagnostic>> {
        let (program, summaries) = crate::known(file, crates)?;
        Ok(Self { path: path.to_owned(), file: file.clone(), program, summaries })
    }
}

/// Lets what the methods below do count for those above, and gives what is wrong then, for each of the files.
/// Where others may use the project, `is_open`, nobody knows what they do with what a method gives.
pub fn settle(all: &mut [&mut Checked], is_open: bool) -> Vec<(usize, Vec<Diagnostic>)> {
    let more: Vec<(usize, More)> = (0..all.len())
        .flat_map(|at| all[at].program.more.iter().map(move |one| (at, one.clone())))
        .collect();
    if more.is_empty() {
        return Vec::new();
    }

    let is_seen = |one: &More| one.name.split('.').all(is_public);
    let hidden = more.iter().filter(|(_, one)| is_open && one.gives && is_seen(one));
    let hidden: Vec<_> = hidden.collect();
    if !hidden.is_empty() {
        return hidden.iter().map(|(at, one)| (*at, vec![homes::more(one.span)])).collect();
    }

    // A file that knows no class below one takes its objects for no more than they are there.
    let mut families = Families::default();
    all.iter().for_each(|one| families.note(&one.program, &one.path));
    all.iter_mut().for_each(|one| families.share(&mut one.program, &one.path));

    let before: Vec<Checked> = all.iter().map(|one| (**one).clone()).collect();
    let found = again(all, &|_, _| true);
    if found.is_empty() {
        return found;
    }

    // Each mistake is told where the method is that brings it, if one alone does.
    let mut told = Vec::new();

    for (at, one) in more.iter().filter(|(_, one)| one.gives) {
        let mut all = before.clone();
        let mut all: Vec<_> = all.iter_mut().collect();
        let is_left = |of: usize, name: &str| {
            (of, name) == (*at, &one.name)
                || !more.iter().any(|(at, one)| (*at, &*one.name) == (of, name))
        };
        for (user, wrong) in again(&mut all, &is_left) {
            told.push((*at, vec![changed(one, &before[user], &wrong[0])]));
        }
    }

    if told.is_empty() {
        return found;
    }
    told
}

/// Says at a method which line changes what it gives.
fn changed(one: &More, user: &Checked, wrong: &Diagnostic) -> Diagnostic {
    let name = one.name.rsplit('.').next().unwrap_or_default();
    let file = user.path.file_name().unwrap_or_default().to_string_lossy();
    let line = user.file.place(wrong.span.start).line;
    let message = format!(
        "`{name}` gives something that others have, and the one above does not. {file}:{line} calls that one: {}",
        wrong.message
    );
    Diagnostic::new(Kind::Type, one.span, message).or("give a copy", "clone(...)")
}

/// Checks all files until none of them says anything new. `counts` says which methods count for those above.
fn again(
    all: &mut [&mut Checked],
    counts: &dyn Fn(usize, &str) -> bool,
) -> Vec<(usize, Vec<Diagnostic>)> {
    let paths: Vec<PathBuf> = all.iter().map(|one| norm_path(&one.path)).collect();
    loop {
        let known: BTreeMap<&PathBuf, (Summaries, Lends)> =
            paths.iter().zip(all.iter()).map(|(path, one)| (path, own(one))).collect();
        let mut below = below(all, &known, counts);

        let (mut found, mut is_done) = (Vec::new(), true);
        for (at, one) in all.iter_mut().enumerate() {
            let here = &paths[at];
            for (path, (summaries, lends)) in known.iter().filter(|(path, _)| **path != here) {
                let way = between(here, path);
                for (name, summary) in summaries {
                    if let Some(old) = one.summaries.get_mut(&moved(&way, name)) {
                        *old = summary.seen_by(&way);
                    }
                }

                for (name, lent) in lends {
                    if let Some(old) = one.program.lends.get_mut(&moved(&way, name)) {
                        old.clone_from(lent);
                    }
                }
            }

            let below = below.remove(here).unwrap_or_default();
            let (wrong, lends, summaries) =
                homes::check(&mut one.program, &one.file, &[], &one.summaries, &below);
            (one.program.lends, one.summaries) = (lends, summaries);
            is_done &= own(one) == known[here];
            one.program.more.clear();
            if !wrong.is_empty() {
                found.push((at, wrong));
            }
        }

        if is_done {
            return found;
        }
    }
}

/// What the functions of a file itself do.
fn own(one: &Checked) -> (Summaries, Lends) {
    let names = one.program.all_functions().map(|(function, class)| name_of(&function.name, class));
    let (mut summaries, mut lends) = (Summaries::new(), Lends::new());
    for name in names {
        if let Some(summary) = one.summaries.get(&name) {
            summaries.insert(name.clone(), summary.clone());
        }
        if let Some(lent) = one.program.lends.get(&name) {
            lends.insert(name, lent.clone());
        }
    }
    (summaries, lends)
}

/// For each file what methods of others do in place of its own.
fn below(
    all: &[&mut Checked],
    known: &BTreeMap<&PathBuf, (Summaries, Lends)>,
    counts: &dyn Fn(usize, &str) -> bool,
) -> BTreeMap<PathBuf, Below> {
    let mut out: BTreeMap<PathBuf, Below> = BTreeMap::new();
    for (at, one) in all.iter().enumerate() {
        let here = norm_path(&one.path);
        let (summaries, lends) = &known[&here];
        for (method, class) in one.program.all_functions() {
            let name = name_of(&method.name, class);
            let Some(summary) = summaries.get(&name).filter(|_| counts(at, &name)) else {
                continue;
            };

            for above in homes::above(&one.program, method, class) {
                let (owner, above) = place(&here, &above);
                if owner == here || !known.contains_key(&owner) {
                    continue;
                }

                let summary = summary.seen_by(&between(&owner, &here));
                let below = out.entry(owner).or_default();
                below.summaries.push((above.clone(), summary));
                below.lends.push((above, lends.get(&name).cloned().unwrap_or_default()));
            }
        }
    }
    out
}
