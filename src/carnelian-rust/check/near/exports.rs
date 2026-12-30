//! What a file that was checked offers to others.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use crate::check::checker::{Checker, Head};
use crate::check::declarations::{is_far, Contract};
use crate::check::near::blueprint::{blueprint, moved_blueprint, Blueprint};
use crate::check::near::moving::{moved, moved_const, moved_head, moved_key, moved_type};
use crate::program::Const;
use crate::types::{Named, Type, TypeParam};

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
    pub copied: HashSet<String>,
    pub declared_eq: HashSet<String>,
    pub open_classes: HashMap<String, Vec<TypeParam>>,
    pub traits: HashMap<String, Contract>,
    pub kept: HashMap<String, BTreeSet<String>>,
    pub derived_traits: HashMap<String, BTreeSet<String>>,
    pub parents: HashMap<String, String>,
    /// Inheritable class blueprints, keyed by full name in this file.
    pub blueprints: BTreeMap<String, Blueprint>,
    pub entering: HashMap<String, bool>,
    pub errors: HashSet<String>,
    pub pythons: HashSet<String>,
    pub enums: HashMap<String, Named>,
    pub variants: HashMap<String, Vec<(String, Head)>>,
    pub consts: HashMap<String, Const>,
    pub class_consts: HashMap<(String, String), Const>,
    /// The names for other types, with what they mean.
    pub types: HashMap<String, Type>,

    /// What the functions do with what they are given.
    pub keeping: HashSet<Key>,
    pub returning: HashSet<Key>,
    pub doubling: HashSet<Key>,
    pub storing: HashSet<Key>,
    pub changing: HashSet<(Key, Type)>,
    pub copied_types: HashMap<Key, BTreeSet<String>>,
}

impl Checker {
    /// The methods that others know. What a type of the language gets without a trait stays in its file.
    fn shown_methods(&self) -> HashMap<(String, String), Head> {
        let is_shown = |(class, method): &(String, String)| {
            if self.above_methods.contains(&(class.clone(), method.clone())) {
                return false;
            }
            let kept = self.kept.get(class).into_iter().flatten();
            let of_trait = |of: &String| self.methods.contains_key(&(of.clone(), method.clone()));
            !is_far(class) || kept.into_iter().any(of_trait)
        };
        let all = self.methods.iter().filter(|(key, _)| is_shown(key));
        all.map(|(key, head)| (key.clone(), head.clone())).collect()
    }

    /// What others can use, now that everything was checked.
    pub fn exports(&mut self) -> Exports {
        let foreign = self.near_types.iter().filter(|(name, _)| name.contains("::"));
        let mut types: HashMap<_, _> =
            foreign.map(|(name, ty)| (name.clone(), ty.clone())).collect();

        let names: Vec<String> = self.written_types.keys().cloned().collect();
        let found = self.found.len();
        for name in names {
            if let Some(ty) = self.renamed_type(&name, Default::default()) {
                types.insert(name, ty);
            }
        }
        self.found.truncate(found);

        let mut blueprints = self.blueprints.clone();
        for class in &self.own_blueprints {
            blueprints.insert(class.name.text.clone(), blueprint(self, class));
        }

        Exports {
            heads: self.heads.clone(),
            methods: self.shown_methods(),
            classes: self.classes.clone(),
            copied: self.copied.clone(),
            declared_eq: self.declared_eq.clone(),
            open_classes: self.open_classes.clone(),

            traits: self.traits.clone(),
            kept: self.kept.clone(),
            derived_traits: self.derived_traits.clone(),
            parents: self.parents.clone(),
            blueprints,
            entering: self.entering.clone(),

            errors: self.errors.clone(),
            pythons: self.pythons.clone(),
            enums: self.enums.clone(),
            variants: self.variants.clone(),
            consts: self.consts.clone(),
            class_consts: self.class_consts.clone(),
            types,

            keeping: self.keeping.clone(),
            returning: self.returning.clone(),
            doubling: self.doubling.clone(),
            storing: self.storing.clone(),
            changing: self.changing.clone(),
            copied_types: self.copied_types.clone(),
        }
    }
}

impl Exports {
    /// Whether the file has something with this name.
    pub fn has(&self, full: &str) -> bool {
        self.heads.contains_key(full)
            || self.enums.contains_key(full)
            || self.traits.contains_key(full)
            || self.consts.contains_key(full)
            || self.types.contains_key(full)
    }

    /// The same as another file sees it, from which `path` leads to this one.
    pub fn seen_by(&self, path: &str) -> Exports {
        let name = |text: &String| moved(path, text);
        let names = |all: &HashSet<String>| all.iter().map(name).collect();
        let keys = |all: &HashSet<Key>| all.iter().map(|key| moved_key(path, key)).collect();

        Exports {
            heads: renamed(path, &self.heads, |one| moved_head(path, one)),
            methods: moved_methods(path, &self.methods),
            classes: names(&self.classes),
            copied: names(&self.copied),
            declared_eq: names(&self.declared_eq),
            open_classes: renamed(path, &self.open_classes, Clone::clone),

            traits: renamed(path, &self.traits, Clone::clone),
            kept: renamed(path, &self.kept, |all| all.iter().map(name).collect()),
            derived_traits: renamed(path, &self.derived_traits, Clone::clone),
            entering: renamed(path, &self.entering, |one| *one),
            parents: renamed(path, &self.parents, name),
            blueprints: moved_blueprints(path, &self.blueprints),
            errors: names(&self.errors),
            pythons: names(&self.pythons),

            enums: renamed(path, &self.enums, |one| Named { name: name(&one.name), ..one.clone() }),
            variants: moved_variants(path, &self.variants),
            consts: renamed(path, &self.consts, |one| moved_const(path, one)),
            class_consts: moved_class_consts(path, &self.class_consts),
            types: renamed(path, &self.types, |ty| moved_type(path, ty)),

            keeping: keys(&self.keeping),
            returning: keys(&self.returning),
            doubling: keys(&self.doubling),
            storing: keys(&self.storing),
            copied_types: self
                .copied_types
                .iter()
                .map(|(key, types)| (moved_key(path, key), types.clone()))
                .collect(),

            changing: self
                .changing
                .iter()
                .map(|(key, ty)| (moved_key(path, key), moved_type(path, ty)))
                .collect(),
        }
    }
}

/// Moves class and enum constants under the path another file uses.
fn moved_class_consts(
    path: &str,
    all: &HashMap<(String, String), Const>,
) -> HashMap<(String, String), Const> {
    all.iter()
        .map(|((owner, name), one)| {
            let moved_one = Const {
                value: one.value.rewritten(&|n| moved(path, n), &|ty| moved_type(path, ty)),
                ..one.clone()
            };
            ((moved(path, owner), name.clone()), moved_one)
        })
        .collect()
}

/// Moves method heads under the path another file uses.
fn moved_methods(
    path: &str,
    all: &HashMap<(String, String), Head>,
) -> HashMap<(String, String), Head> {
    all.iter()
        .map(|((class, method), head)| {
            ((moved(path, class), method.clone()), moved_head(path, head))
        })
        .collect()
}

/// Moves enum variant heads under the path another file uses.
fn moved_variants(
    path: &str,
    all: &HashMap<String, Vec<(String, Head)>>,
) -> HashMap<String, Vec<(String, Head)>> {
    renamed(path, all, |heads| {
        heads.iter().map(|(one, head)| (one.clone(), moved_head(path, head))).collect()
    })
}

/// Moves class blueprints under the path another file uses.
fn moved_blueprints(path: &str, all: &BTreeMap<String, Blueprint>) -> BTreeMap<String, Blueprint> {
    all.iter().map(|(text, one)| (moved(path, text), moved_blueprint(path, one))).collect()
}

/// The same under the names that another file has for them, from which `path` leads here.
fn renamed<T, U>(
    path: &str,
    all: &HashMap<String, T>,
    change: impl Fn(&T) -> U,
) -> HashMap<String, U> {
    all.iter().map(|(text, one)| (moved(path, text), change(one))).collect()
}
