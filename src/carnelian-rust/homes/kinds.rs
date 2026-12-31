//! What may stand where a program names a class that has others below it, or a trait.

use std::collections::{BTreeSet, HashMap};

use crate::program::Program;
use crate::types::Type;

/// The families of a program.
pub struct Kinds {
    /// For each class those below it, however far, and for each trait what has it, as far as this file knows them.
    below: HashMap<String, Vec<Type>>,
    /// The classes that have others below them anywhere in the project.
    open: BTreeSet<String>,
}

impl Kinds {
    /// Looks at every class, enum and `implement` that the program knows.
    pub fn new(program: &Program) -> Self {
        let mut below: HashMap<String, Vec<Type>> = HashMap::new();
        let mut add = |of: &str, one: &Type| {
            let all = below.entry(of.to_owned()).or_default();
            if !all.contains(one) {
                all.push(one.clone());
            }
        };

        let all = || program.classes.iter().chain(&program.others).filter(|one| !one.is_error);
        let parent = |of: &str| all().find(|one| one.name.path == of)?.parent.as_deref();
        for class in all() {
            let ty = Type::Class(class.name.clone(), Vec::new());
            let above = std::iter::successors(class.parent.as_deref(), |of| parent(of));
            above.for_each(|of| add(of, &ty));
            class.kept.iter().for_each(|of| add(of, &ty));
        }

        for one in program.enums.iter().chain(&program.other_enums) {
            one.kept.iter().for_each(|of| add(of, &one.ty));
        }
        for one in &program.added {
            one.contract.iter().for_each(|of| add(of, &one.ty));
        }
        Self { below, open: program.parents.clone() }
    }

    /// What else a value may be than what its type names.
    pub fn below(&self, ty: &Type) -> &[Type] {
        let name = match ty {
            Type::Class(name, _) => &name.path,
            Type::Any(name, _) => name,
            _ => return &[],
        };
        self.below.get(name).map_or(&[], Vec::as_slice)
    }

    /// Whether a value of this type may be of one that nobody sees here.
    pub fn is_open(&self, ty: &Type) -> bool {
        match ty {
            Type::Any(..) | Type::Param(_) => true,
            Type::Class(name, _) => self.open.contains(&name.path),
            _ => false,
        }
    }

    /// Whether one of these types is that of a class above the other one.
    pub fn are_related(&self, one: &Type, other: &Type) -> bool {
        let is_above = |one: &Type, other: &Type| {
            self.below(one).iter().any(|ty| ty.key().is_some() && ty.key() == other.key())
        };
        is_above(one, other) || is_above(other, one)
    }
}
