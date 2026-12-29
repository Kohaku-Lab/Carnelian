//! What a file that was checked offers to others.

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::check::checker::{Checker, Head};
use crate::check::near::moving::{moved, moved_const, moved_head, moved_key, moved_type};
use crate::program::Const;
use crate::types::{Named, Type};

/// A function or a method, by the name of its class and its own.
type Key = (Option<String>, String);

/// The files that a file takes names from, by the path that leads to each. One that cannot be used says
/// why.
pub type Near = BTreeMap<String, Result<Exports, String>>;

/// Everything that is known about a file, and about what it takes from others. A name of another file
/// has the path that leads there.
#[derive(Clone, Default)]
pub struct Exports {
    pub heads: HashMap<String, Head>,
    pub methods: HashMap<(String, String), Head>,
    pub classes: HashSet<String>,
    pub errors: HashSet<String>,
    pub pythons: HashSet<String>,
    pub enums: HashMap<String, Named>,
    pub variants: HashMap<String, Vec<(String, Head)>>,
    pub consts: HashMap<String, Const>,
    /// The names for other types, with what they mean.
    pub types: HashMap<String, Type>,

    /// What the functions do with what they are given.
    pub keeping: HashSet<Key>,
    pub returning: HashSet<Key>,
    pub storing: HashSet<Key>,
    pub changing: HashSet<(Key, Type)>,
}

impl Checker {
    /// What others can use, now that everything was checked.
    pub fn exports(&mut self) -> Exports {
        let names: Vec<String> = self.written_types.keys().cloned().collect();
        let found = self.found.len();
        let types = names.into_iter().filter_map(|name| {
            let ty = self.renamed_type(&name, Default::default())?;
            Some((name, ty))
        });
        let types = types.collect();
        self.found.truncate(found);

        Exports {
            heads: self.heads.clone(),
            methods: self.methods.clone(),
            classes: self.classes.clone(),
            errors: self.errors.clone(),
            pythons: self.pythons.clone(),
            enums: self.enums.clone(),
            variants: self.variants.clone(),
            consts: self.consts.clone(),
            types,

            keeping: self.keeping.clone(),
            returning: self.returning.clone(),
            storing: self.storing.clone(),
            changing: self.changing.clone(),
        }
    }
}

impl Exports {
    /// The same as another file sees it, from which `path` leads to this one.
    pub fn seen_by(&self, path: &str) -> Exports {
        let name = |text: &String| moved(path, text);
        let names = |all: &HashSet<String>| all.iter().map(name).collect();
        let keys = |all: &HashSet<Key>| all.iter().map(|key| moved_key(path, key)).collect();

        let methods = self
            .methods
            .iter()
            .map(|((class, method), head)| ((name(class), method.clone()), moved_head(path, head)));
        let enums = self.enums.iter().map(|(text, one)| {
            let one = Named { name: name(text), ..one.clone() };
            (name(text), one)
        });

        let variants = self.variants.iter().map(|(text, heads)| {
            let heads = heads.iter().map(|(one, head)| (one.clone(), moved_head(path, head)));
            (name(text), heads.collect())
        });
        let changing = self.changing.iter();

        Exports {
            heads: self
                .heads
                .iter()
                .map(|(text, one)| (name(text), moved_head(path, one)))
                .collect(),
            methods: methods.collect(),
            classes: names(&self.classes),
            errors: names(&self.errors),
            pythons: names(&self.pythons),

            enums: enums.collect(),
            variants: variants.collect(),
            consts: self
                .consts
                .iter()
                .map(|(text, one)| (name(text), moved_const(path, one)))
                .collect(),
            types: self.types.iter().map(|(text, ty)| (name(text), moved_type(path, ty))).collect(),

            keeping: keys(&self.keeping),
            returning: keys(&self.returning),
            storing: keys(&self.storing),
            changing: changing
                .map(|(key, ty)| (moved_key(path, key), moved_type(path, ty)))
                .collect(),
        }
    }
}
