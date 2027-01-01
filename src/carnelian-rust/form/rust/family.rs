//! What a class has from those above it, and what every kind of a class can do.

use crate::form::rust::{Abilities, Field, Function, Struct};

/// The part of an object that it has as one of a class above.
#[derive(Clone, Debug)]
pub struct Above {
    /// The member that has the part, and its type.
    pub name: String,
    pub ty: String,
    pub public: bool,
    /// How many of the fields stand in it.
    pub count: usize,
}

/// A class that others are a kind of, as one of its kinds sees it.
#[derive(Clone, Debug)]
pub struct Family {
    /// The trait of all its kinds.
    pub kind: String,
    /// The handle that may lead to any of them, and the data of the class itself.
    pub handle: String,
    pub data: String,
    /// The way from the data of the kind to the part that it has from this class. A class is a kind of itself.
    pub path: String,
    /// Whether one of its kinds is written as JSON, and as a row.
    pub to_json: bool,
    pub to_csv: bool,
    /// Whether its objects may go from one thread to another, with the pointers that Python has, too.
    pub crosses: bool,
    /// Whether its `__eq__` takes both objects wherever they stand.
    pub compares_anywhere: bool,
    /// Its fields that may lead to another one of the family.
    pub links: Vec<String>,
    /// The methods that this class has and no class above it.
    pub methods: Vec<Asked>,
    /// Whether nothing is above it.
    pub is_top: bool,
}

/// A method that the handle of a class asks the object for.
#[derive(Clone, Debug)]
pub struct Asked {
    pub function: Function,
    /// The trait of the program that it is for.
    pub of: Option<String>,
    /// What stands behind the name of the class, for a constant or a method that belongs to that.
    pub in_class: Option<String>,
}

impl Struct {
    /// The fields that stand in the object itself.
    pub fn own_fields(&self) -> &[Field] {
        &self.fields[self.above.first().map_or(0, |one| one.count)..]
    }

    /// The members of the object: the part from above, and its own fields.
    pub fn members(&self) -> Vec<&str> {
        let above = self.above.first().map(|one| one.name.as_str());
        above.into_iter().chain(self.own_fields().iter().map(|one| one.name.as_str())).collect()
    }

    /// The data with `values`, which are `name: value` for each of the fields.
    pub fn filled(&self, name: &str, values: &[String]) -> String {
        let mut names: Vec<&str> = vec![name];
        names.extend(self.above.iter().map(|one| one.ty.as_str()));
        let mut made = String::new();

        // From the class at the top down to this one, each has the one above as its first member.
        for at in (0..names.len()).rev() {
            let from = self.above.get(at).map_or(0, |one| one.count);
            let to = if at == 0 { values.len() } else { self.above[at - 1].count };
            let above = self.above.get(at).map(|one| format!("{}: {made}", one.name));
            let all: Vec<_> = above.into_iter().chain(values[from..to].iter().cloned()).collect();
            made = format!("{} {{ {} }}", names[at], all.join(", ")).replace("{  }", "{}");
        }
        made
    }
}

impl Abilities {
    /// The call that has `one` compare itself with `other`, which is a reference.
    pub fn compared(&self, method: &str, one: &str, other: &str) -> String {
        let read = if self.is_plain { "*" } else { "" };
        match self.compared_as.iter().find(|(name, _)| *name == method) {
            Some((_, handle)) => format!("{one}.{method}(&{handle}::from({other}.clone()))"),
            None => format!("{one}.{method}({read}{other})"),
        }
    }

    /// Only what is for the traits of the program, for another handle to the same object.
    pub fn only_contracts(&self, handle: &str) -> Self {
        Self {
            name: handle.to_owned(),
            says_equal: false,
            equals_in_place: false,
            equal_bounds: None,

            says_hash: false,
            says_less: false,
            says_at_most: false,
            says_text: false,
            says_repr: false,
            says_in_place: false,
            ..self.clone()
        }
    }
}

/// What an error has because it is a kind of another one, or because others are a kind of it.
#[derive(Clone, Debug, Default)]
pub struct ErrorFamily {
    /// Whether an error of a class below stands in its place somewhere.
    pub is_open: bool,
    /// Whether a copy of something may have it inside.
    pub is_copied: bool,
    /// Whether it gets a cause anywhere in the project.
    pub is_caused: bool,
    /// Whether a cause can be supplied through a parent or explicitly cleared.
    pub through_parent: bool,
    pub clears: bool,
    /// Whether Python has it, in a project of which Python has something.
    pub in_python: Option<bool>,
    /// How one in the place of another gives its `repr`, in a project where somebody asks for that.
    pub says: Option<&'static str>,
    /// Whether it has a method that gives its name and what it holds.
    pub is_named: bool,
    /// The method that gives its `repr`.
    pub repr: &'static str,
    /// Its name in the program.
    pub written: String,
    /// The trait of those below.
    pub kind: String,
    /// The fields for the cause and for the error in the place of this one.
    pub cause: String,
    pub slot: String,
    /// The methods for which the error in its place is asked.
    pub asked: Vec<Function>,
    pub above: Option<ErrorAbove>,
}

/// The nearest error above another one, if that ever stands in its place.
#[derive(Clone, Debug)]
pub struct ErrorAbove {
    pub ty: String,
    pub kind: String,
    pub fields: Vec<String>,
    pub asked: Vec<Function>,
    /// The types of those further above, the nearest first.
    pub others: Vec<String>,
}
