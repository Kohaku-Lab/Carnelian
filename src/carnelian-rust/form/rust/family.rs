//! What a class has from those above it, and what every kind of a class can do.

use crate::form::rust::{Field, Function, Struct};
use crate::source::Span;

/// The part of an object that it has as one of a class above.
#[derive(Clone, Debug)]
pub struct Above {
    /// The member that has the part, and its type.
    pub name: String,
    pub ty: String,
    /// How many of the fields stand in it.
    pub count: usize,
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

/// The trait of a class of which the program says `any`, and every kind of that class.
#[derive(Clone, Debug)]
pub struct Kinds {
    /// Whether everybody who has such an object shares it, so that a field has to be looked up in it.
    pub is_shared: bool,
    pub public: bool,
    /// Whether this file defines the trait itself, or only implements one from another file.
    pub defines: bool,
    pub name: String,
    /// The name of the class.
    pub of: String,
    /// The traits that every kind of it has besides.
    pub above: Vec<String>,
    /// The name of each field, what gives a look at it, and whether that is a copy.
    pub fields: Vec<(String, String, bool)>,
    pub methods: Vec<Function>,
    /// Each kind of it.
    pub kinds: Vec<Kind>,
    pub span: Span,
}

/// One class that is a kind of another.
#[derive(Clone, Debug)]
pub struct Kind {
    pub name: String,
    /// The way to each field of the class above.
    pub fields: Vec<String>,
    pub span: Span,
}
