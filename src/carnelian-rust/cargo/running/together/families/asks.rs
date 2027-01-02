//! Objects that a program shows, compares or writes by a class above their own.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::cargo::running::together::families::kinds::named;
use crate::cargo::running::together::families::records::{place, Place};
use crate::diagnostics::{Diagnostic, Kind};
use crate::program::{Ask, Program};
use crate::stdlib::ROOT;

/// Where a program asks for something: the file and the line.
type Line = (PathBuf, usize);

/// What all files together ask of the objects of a class.
#[derive(Default)]
pub struct Asks {
    /// The first line that asks for it, for each class.
    wanted: BTreeMap<(Place, Ask), Line>,
    /// The class above each one that has one.
    above: BTreeMap<Place, Place>,
    /// The classes in whose place some file has an object of one below.
    used: BTreeSet<Place>,
    /// The classes of which an object of a class below also has to do it.
    leads: BTreeMap<(Place, Ask), Vec<Place>>,
    /// The traits with what has each of them.
    kept: BTreeSet<(Place, Place)>,
    /// The classes and enums with a field that cannot be copied.
    uncopied: BTreeSet<Place>,
    errors: BTreeSet<Place>,
}

impl Asks {
    /// Notes what a file knows of them.
    pub fn note(&mut self, program: &Program, here: &Path) {
        self.used.extend(program.asks.used.iter().map(|name| place(here, name)));
        for ((name, ask), line) in &program.asks.wanted {
            let key = (place(here, name), *ask);
            self.wanted.entry(key).or_insert_with(|| (here.to_owned(), *line));
        }

        for class in program.classes.iter().chain(&program.others) {
            if class.is_error {
                self.errors.insert(place(here, &class.name.path));
            }
            if let Some(parent) = &class.parent {
                self.above.insert(place(here, &class.name.path), place(here, parent));
            }
        }
        self.note_traits(program, here);

        self.note_fields(program, here);
        for (key, entry) in &program.library {
            self.note_fields(&entry.0, &Path::new(ROOT).join(key));
        }
    }

    /// Notes what the fields of a file lead to, and those that cannot be copied.
    fn note_fields(&mut self, program: &Program, here: &Path) {
        let lacking = program.asks.lacking.iter().filter(|one| one.ask == Ask::Copied);
        self.uncopied.extend(lacking.map(|one| place(here, &one.class)));
        for ((name, ask), others) in &program.asks.leads {
            let others = others.iter().map(|one| place(here, one)).collect();
            self.leads.insert((place(here, name), *ask), others);
        }
    }

    /// Notes what has the traits of the program.
    fn note_traits(&mut self, program: &Program, here: &Path) {
        let classes = program.classes.iter().map(|one| (one.name.path.as_str(), &one.kept));
        let enums = program.enums.iter().map(|one| (one.name.as_str(), &one.kept));
        for (name, kept) in classes.chain(enums) {
            self.kept.extend(kept.iter().map(|of| (place(here, of), place(here, name))));
        }
        for one in &program.added {
            if let (Some(of), Some(name)) = (&one.contract, one.ty.key()) {
                self.kept.insert((place(here, of), place(here, name)));
            }
        }
    }

    /// Tells a program, and the modules of the library in it, which of their types have an object that cannot be
    /// copied.
    pub fn share(&self, program: &mut Program, here: &Path) {
        let mut all = self.uncopied.clone();
        loop {
            let before = all.len();
            let inside = self.leads.iter().filter(|((_, ask), others)| {
                *ask == Ask::Copied && others.iter().any(|one| all.contains(one))
            });
            let inside = inside.map(|((name, _), _)| name.clone());
            let below = self.above.iter().filter(|(_, above)| all.contains(above));
            let below = below.map(|(name, _)| name.clone());
            let kept = self.kept.iter().filter(|(_, name)| all.contains(name));
            let kept = kept.map(|(of, _)| of.clone());

            let more: Vec<_> = inside.chain(below).chain(kept).collect();
            all.extend(more);
            if all.len() == before {
                break;
            }
        }

        program.uncopied = among(program, here, &all);

        let copied = self.copied_errors();
        program.copied_errors = named(program, |name| copied.contains(&place(here, name)));
        for (key, entry) in &mut program.library {
            let here = Path::new(ROOT).join(key);
            let found = named(&entry.0, |name| copied.contains(&(here.clone(), name.to_owned())));
            let uncopied = among(&entry.0, &here, &all);
            if !found.is_empty() || !uncopied.is_empty() {
                let module = &mut Arc::make_mut(entry).0;
                (module.copied_errors, module.uncopied) = (found, uncopied);
            }
        }
    }

    /// The errors that stand in something which can be copied, with all others of their families.
    fn copied_errors(&self) -> BTreeSet<Place> {
        let wanted = self.wanted.keys().filter(|(_, ask)| *ask == Ask::Copied);
        let wanted = wanted.map(|(name, _)| name);
        let of_objects = self
            .leads
            .iter()
            .filter(|((name, ask), _)| *ask == Ask::Copied && !self.errors.contains(name));
        let inside = of_objects.flat_map(|(_, others)| others);

        let mut open: Vec<&Place> = wanted.chain(inside).collect();
        let mut found = BTreeSet::new();
        while let Some(one) = open.pop() {
            if !self.errors.contains(one) || !found.insert(one.clone()) {
                continue;
            }

            open.extend(self.leads.get(&(one.clone(), Ask::Copied)).into_iter().flatten());
            open.extend(self.above.get(one));
            open.extend(self.above.iter().filter(|(_, above)| *above == one).map(|(name, _)| name));
        }
        found
    }

    /// The fields of a file that cannot do what some file asks of a class above.
    pub fn refused(&self, program: &Program, here: &Path) -> Vec<Diagnostic> {
        if program.asks.lacking.is_empty() {
            return Vec::new();
        }

        let all = self.settled();
        let lacking = program.asks.lacking.iter();
        let found = lacking.filter_map(|one| {
            let of = place(here, &one.class);
            let (file, line) = all.get(&(of.clone(), one.ask))?;
            let is_named = self.wanted.contains_key(&(of.clone(), one.ask));
            let above = self.above.get(&of).map_or(&of.1, |above| &above.1);
            let file = file.file_name().unwrap_or_default().to_string_lossy();

            let (cannot, does) = one.ask.words();
            let what = match is_named || *above == of.1 {
                true => format!("`{}`", of.1),
                false => format!("any {above}, which a {} may be", of.1),
            };
            let message = format!("`{}` {cannot}, and {file}:{line} {does} {what}", one.field);

            let wrong = Diagnostic::new(Kind::Type, one.span, message);

            Some(match one.ask {
                Ask::Shown => wrong.or("say how in its class", "def __repr__(self) -> str:"),
                Ask::Compared => {
                    let write = format!("def __eq__(self, other: {above}) -> bool:");
                    wrong.or("say how in its class", write)
                }
                Ask::Written => wrong.or("keep it out of the text", format!("_{}", one.field)),
                Ask::Copied => wrong.or("make a new one there", format!("{}(...)", of.1)),
                Ask::Changed => wrong.or("keep its text", format!("str({})", one.field)),
            })
        });
        found.collect()
    }

    /// The same as `wanted`, with the classes below each one and what their objects lead to.
    fn settled(&self) -> BTreeMap<(Place, Ask), &Line> {
        let mut all: BTreeMap<_, _> =
            self.wanted.iter().map(|(key, line)| (key.clone(), line)).collect();
        let mut open: Vec<_> = all.keys().cloned().collect();

        while let Some((one, ask)) = open.pop() {
            let line = all[&(one.clone(), ask)];
            let is_used = self.used.contains(&one);
            let below = self.above.iter().filter(|(_, above)| is_used && **above == one);
            let below = below.map(|(name, _)| name.clone());
            let inside = self.leads.get(&(one.clone(), ask)).into_iter().flatten().cloned();

            let kept = self.kept.iter().filter(|(of, _)| *of == one).map(|(_, name)| name.clone());

            for name in below.chain(inside).chain(kept) {
                let key = (name, ask);
                if !all.contains_key(&key) {
                    all.insert(key.clone(), line);
                    open.push(key);
                }
            }
        }
        self.inherited_copies(&mut all);
        all
    }

    /// A copy also needs inherited fields. Checking them must not ask for copies of siblings.
    fn inherited_copies(&self, all: &mut BTreeMap<(Place, Ask), &Line>) {
        let mut open: Vec<_> = all.keys().filter(|(_, ask)| *ask == Ask::Copied).cloned().collect();
        while let Some(key) = open.pop() {
            let Some(parent) = self.above.get(&key.0) else { continue };
            let above = (parent.clone(), Ask::Copied);
            if !all.contains_key(&above) {
                all.insert(above.clone(), all[&key]);
                open.push(above);
            }
        }
    }
}

/// The classes, enums and traits of a file that are among these.
fn among(program: &Program, here: &Path, all: &BTreeSet<Place>) -> BTreeSet<String> {
    let classes = program.classes.iter().map(|one| &one.name.path);
    let enums = program.enums.iter().map(|one| &one.name);
    let names = classes.chain(enums).chain(program.traits.iter().map(|one| &one.name));
    names.filter(|name| all.contains(&place(here, name))).cloned().collect()
}
