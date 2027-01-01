//! Which classes of a program are a kind of others.

use crate::program::{Class, Program};
use crate::types::{ClassName, Type};

impl Program {
    /// Whether an object of this type may be of a class below.
    pub fn has_kinds(&self, ty: &Type) -> bool {
        matches!(ty.bare(), Type::Class(name, _) if self.parents.contains(&name.path))
    }

    /// The classes above another one, the nearest first.
    pub fn above<'a>(&'a self, class: &'a Class) -> impl Iterator<Item = &'a str> {
        let all = || self.classes.iter().chain(&self.others);
        let parent = move |of: &&str| all().find(|one| one.name.path == **of)?.parent.as_deref();
        std::iter::successors(class.parent.as_deref(), parent)
    }

    /// Whether a class is another one or a kind of it.
    pub fn is_below(&self, class: &str, of: &str) -> bool {
        let mut all = self.classes.iter().chain(&self.others);
        let one = all.find(|one| one.name.path == class);
        class == of || one.is_some_and(|one| self.above(one).any(|above| above == of))
    }

    /// The class at the top above another one.
    pub fn top_of(&self, class: &str) -> Option<&ClassName> {
        let find =
            |name: &str| self.classes.iter().chain(&self.others).find(|one| one.name.path == name);
        Some(&find(self.above(find(class)?).last()?)?.name)
    }

    /// Whether the pointers to objects of a class know the names for their parts.
    pub fn is_rooted(&self, class: &Class) -> bool {
        class.owns_parts() || self.rooted.contains(&class.name.path)
    }
}
