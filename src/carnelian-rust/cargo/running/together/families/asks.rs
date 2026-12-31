//! Objects that a program shows, compares or writes by a class above their own.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::cargo::running::together::families::records::{place, Place};
use crate::diagnostics::{Diagnostic, Kind};
use crate::program::{Ask, Program};

/// Where a program asks for something: the file and the line.
type Line = (PathBuf, usize);

/// What all files together ask of the objects of a class.
#[derive(Default)]
pub struct Asks {
    /// The first line that asks for it, for each class.
    wanted: BTreeMap<(Place, Ask), Line>,
    /// The class above each one that has one.
    above: BTreeMap<Place, Place>,
    /// The classes of which an object of a class below also has to do it.
    leads: BTreeMap<(Place, Ask), Vec<Place>>,
}

impl Asks {
    /// Notes what a file knows of them.
    pub fn note(&mut self, program: &Program, here: &Path) {
        for ((name, ask), line) in &program.asks.wanted {
            let key = (place(here, name), *ask);
            self.wanted.entry(key).or_insert_with(|| (here.to_owned(), *line));
        }

        for class in program.classes.iter().chain(&program.others).filter(|one| !one.is_error) {
            if let Some(parent) = &class.parent {
                self.above.insert(place(here, &class.name.path), place(here, parent));
            }
        }
        for ((name, ask), others) in &program.asks.leads {
            let others = others.iter().map(|one| place(here, one)).collect();
            self.leads.insert((place(here, name), *ask), others);
        }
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
            let above = &self.above.get(&of)?.1;
            let file = file.file_name().unwrap_or_default().to_string_lossy();

            let (cannot, does) = one.ask.words();
            let message = format!(
                "`{}` {cannot}, and {file}:{line} {does} any {above}, which a {} may be",
                one.field, of.1
            );

            let wrong = Diagnostic::new(Kind::Type, one.span, message);
            Some(match one.ask {
                Ask::Shown => wrong.or("say how in its class", "def __repr__(self) -> str:"),
                Ask::Compared => {
                    let write = format!("def __eq__(self, other: {above}) -> bool:");
                    wrong.or("say how in its class", write)
                }
                Ask::Written => wrong.or("keep it out of the text", format!("_{}", one.field)),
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
            let below = self.above.iter().filter(|(_, above)| **above == one);
            let below = below.map(|(name, _)| name.clone());
            let inside = self.leads.get(&(one.clone(), ask)).into_iter().flatten().cloned();

            for name in below.chain(inside) {
                let key = (name, ask);
                if !all.contains_key(&key) {
                    all.insert(key.clone(), line);
                    open.push(key);
                }
            }
        }
        all
    }
}
