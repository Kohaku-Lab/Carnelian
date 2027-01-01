//! Which types a value of a type can hold.

use std::collections::{HashMap, HashSet};

use crate::homes::kinds::Kinds;
use crate::program::Program;
use crate::types::Type;

/// Whether a value is an object, which others can have, too, and which stays the same one while it changes.
pub fn is_object(ty: &Type) -> bool {
    match ty.bare().held() {
        Type::List(_) | Type::Set(_) | Type::Dict(..) | Type::Any(..) => true,
        Type::Class(name, _) => !name.is_error,
        Type::Rust(one) => one.can_change && !one.borrows,
        _ => false,
    }
}

/// Whether such an object is right behind a pointer that is opened to get to it.
pub fn is_behind(ty: &Type) -> bool {
    is_object(ty) && !matches!(ty, Type::Maybe(_) | Type::Any(..))
}

/// The type of the object that a value of this type is or may be, also where it stands right in something else.
fn object(ty: &Type) -> &Type {
    ty.bare().held().bare()
}

/// The types of the fields and parts of what a program declares.
pub struct Reach {
    parts: HashMap<String, Vec<Type>>,
    /// The fields with their things right in them, each with the class.
    own_fields: HashSet<(String, String)>,
    /// The classes and enums that say themselves how to compare, show or count their objects.
    own_ways: HashSet<String>,
    /// Constructors that give a fresh object with no other names.
    pub(super) makers: HashSet<String>,
    kinds: Kinds,
}

/// Standard types that run nothing at their end. What is in them is another question.
const PASSIVE: [&str; 10] = [
    "std::fs::File",
    "std::io::BufReader",
    "std::io::Cursor",
    "std::vec::Vec",
    "std::string::String",
    "std::ffi::OsString",
    "std::path::PathBuf",
    "std::time::Instant",
    "std::time::Duration",
    "std::time::SystemTime",
];

/// Methods that run where nobody writes their names.
const OWN_WAYS: [&str; 10] = [
    "__eq__", "__hash__", "__lt__", "__le__", "__gt__", "__ge__", "__str__", "__repr__",
    "__bool__", "__len__",
];

impl Reach {
    /// Looks at every class and enum that the program knows.
    pub fn new(program: &Program) -> Self {
        let classes = program.classes.iter().chain(&program.others);
        let classes = classes.map(|one| {
            (one.name.path.clone(), one.fields.iter().map(|field| field.ty.clone()).collect())
        });

        let enums = program.enums.iter().chain(&program.other_enums).map(|one| {
            let parts = one.variants.iter().flat_map(|variant| &variant.parts);
            (one.name.clone(), parts.map(|part| part.ty.clone()).collect())
        });
        let own_ways = program.all_functions().filter_map(|(one, class)| {
            OWN_WAYS.contains(&one.name.as_str()).then(|| class.map(str::to_owned)).flatten()
        });

        let others = program
            .others
            .iter()
            .filter(|class| class.methods.iter().any(|one| OWN_WAYS.contains(&one.name.as_str())));
        let own_ways = own_ways.chain(others.map(|class| class.name.path.clone())).collect();

        let own_fields = program.classes.iter().chain(&program.others).flat_map(|one| {
            let own = one.fields.iter().filter(|field| matches!(field.ty, Type::Own(_)));
            own.map(|field| (one.name.path.clone(), field.name.clone()))
        });
        let own_fields = own_fields.collect();

        let makers = program
            .classes
            .iter()
            .chain(&program.others)
            .filter(|one| one.made_directly().is_some())
            .map(|one| format!("{}::new", one.name.path))
            .collect();
        let kinds = Kinds::new(program);
        Self { parts: classes.chain(enums).collect(), own_fields, own_ways, makers, kinds }
    }

    /// Whether something of the type `wanted` can be a value of the type `from`, or be in one.
    pub fn holds(&self, from: &Type, wanted: &Type) -> bool {
        let wanted = object(wanted);
        let mut open = vec![from.clone()];
        let mut seen: Vec<Type> = Vec::new();

        while let Some(ty) = open.pop() {
            let ty = object(&ty).clone();
            if seen.contains(&ty) {
                continue;
            }

            // What is any of several may be one that nobody sees here.
            let is_kind = |one: &Type, other: &Type| {
                matches!(one, Type::Any(..)) && matches!(other, Type::Any(..) | Type::Class(..))
            };
            if ty == *wanted || is_kind(&ty, wanted) || is_kind(wanted, &ty) {
                return true;
            }

            // An object below a class may have fields that nobody sees here.
            if self.kinds.are_related(&ty, wanted) || self.hides(&ty) && wanted.can_change() {
                return true;
            }
            open.extend(self.inside(&ty));
            seen.push(ty);
        }
        false
    }

    /// Whether lines of the program run where a value of this type is compared, shown or counted.
    pub fn has_methods(&self, ty: &Type) -> bool {
        self.within(ty).iter().any(|one| match one {
            Type::Any(..) | Type::Param(_) => true,
            one if self.hides(one) => true,
            one => std::iter::once(one)
                .chain(self.kinds.below(one))
                .any(|one| one.key().is_some_and(|name| self.own_ways.contains(name))),
        })
    }

    /// Whether dropping this value can run foreign or user code, including in its contents.
    pub fn runs_at_its_end(&self, ty: &Type) -> bool {
        self.contents(ty, true).iter().any(|one| match one {
            Type::Iterator(_) | Type::Any(..) | Type::Param(_) | Type::Function(_) => true,
            Type::Rust(value) => !PASSIVE.contains(&value.path.as_str()),
            Type::Broken => true,
            Type::Class(name, _) => self.hides(one) || !self.parts.contains_key(&name.path),
            Type::Enum(one) => !self.parts.contains_key(&one.name),
            _ => false,
        })
    }

    /// A type and those of what stands right inside of it, with no pointer in between.
    pub fn directly(&self, ty: &Type) -> Vec<Type> {
        let mut all = vec![ty.bare().held().clone()];
        let mut at = 0;

        while at < all.len() {
            // What stands right in it is of the very class that is written there.
            let parts = if at == 0 { self.written(&all[at]) } else { self.exactly(&all[at]) };
            for inner in parts {
                if let Type::Own(inner) = inner {
                    let inner = inner.bare().clone();
                    if !all.contains(&inner) {
                        all.push(inner);
                    }
                }
            }

            at += 1;
        }
        all
    }

    /// Whether a field has its thing right in it, where names may lead.
    pub fn is_own_field(&self, of: &Type, name: &str) -> bool {
        let Type::Class(class, _) = object(of) else { return false };
        self.own_fields.contains(&(class.path.clone(), name.to_owned()))
    }

    /// Whether something stands right in a value of this type.
    pub fn has_own_things(&self, ty: &Type) -> bool {
        self.written(ty).iter().any(|one| matches!(one, Type::Own(_)))
    }

    /// Whether there may be names for what is one step inside. A number or a text has none.
    pub fn has_things(&self, ty: &Type) -> bool {
        let is_value = |one: &Type| one.is_plain() || matches!(one, Type::Str | Type::Bytes);
        self.inside(ty).iter().any(|one| matches!(one, Type::Param(_)) || !is_value(one))
    }

    /// Whether values of these two types may be the same object.
    pub fn may_be(&self, one: &Type, other: &Type) -> bool {
        let is_open = |ty: &Type| matches!(ty, Type::Any(..) | Type::Param(_));
        let is_same = one == other || self.kinds.are_related(one, other);
        one.can_change() && other.can_change() && (is_same || is_open(one) || is_open(other))
    }

    /// Whether a value may be of a type that nobody sees here, so that anything may happen in its methods.
    pub fn is_open(&self, ty: &Type) -> bool {
        self.kinds.is_open(ty)
    }

    /// Whether an object of a class may be of one below it, which has fields that nobody sees here.
    pub fn hides(&self, ty: &Type) -> bool {
        matches!(ty, Type::Class(..)) && self.kinds.is_open(ty)
    }

    /// Whether something that can change may be in values of both types.
    pub fn meet(&self, one: &Type, other: &Type) -> bool {
        self.within(one).iter().any(|ty| ty.can_observe_changes() && self.holds(other, ty))
    }

    /// Whether something that can change may be in both a value of the type `one` and, one step or more, inside
    /// of one of the type `ty`. A list of numbers has none inside.
    pub fn meets_inside(&self, one: &Type, ty: &Type) -> bool {
        match object(ty) {
            Type::List(_) | Type::Set(_) | Type::Dict(..) | Type::Tuple(_) => {
                self.inside(object(ty)).iter().any(|inner| self.meet(one, inner))
            }
            ty => self.meet(one, ty),
        }
    }

    /// Every type of a value that may be in one of the type `from`, and that type itself.
    pub(super) fn within(&self, from: &Type) -> Vec<Type> {
        self.contents(from, false)
    }

    /// The types of everything in a value. With `dropping`, those that a Rust type hides count, too.
    fn contents(&self, from: &Type, dropping: bool) -> Vec<Type> {
        let mut open = vec![from.clone()];
        let mut seen: Vec<Type> = Vec::new();

        while let Some(ty) = open.pop() {
            let ty = object(&ty).clone();
            if !seen.contains(&ty) {
                if let (true, Type::Rust(one)) = (dropping, &ty) {
                    // A Copy value runs no destructor, including through its type arguments.
                    if one.is_copy {
                        continue;
                    }
                    open.extend(one.args.iter().cloned());
                }

                open.extend(self.inside(&ty));
                seen.push(ty);
            }
        }
        seen
    }

    /// The types of what is one step inside of a value. What stands right in it can be reached and change as well
    /// as what is behind a pointer, so that nothing here says which it is.
    pub fn inside(&self, ty: &Type) -> Vec<Type> {
        // What a function or an iterator gives may be something that it found around it.
        if let Type::Function(one) | Type::Iterator(one) = ty.bare() {
            return vec![one.gives.held().clone()];
        }
        if let Type::Rust(one) = ty {
            if ty.atomic_state() {
                return one.args.clone();
            }
        }
        self.written(ty).iter().map(|one| one.held().clone()).collect()
    }

    /// The same as the program writes them, with `own`, in this class and in those that may stand for it.
    pub(super) fn written(&self, ty: &Type) -> Vec<Type> {
        let ty = ty.held();
        let mut all = self.exactly(ty);

        // Two of the same type count twice, as they are two places.
        all.extend(self.kinds.below(ty).iter().flat_map(|one| self.exactly(one)));
        all
    }

    /// The same in a value that is of this very type.
    pub(super) fn exactly(&self, ty: &Type) -> Vec<Type> {
        match ty.held() {
            Type::List(item) | Type::Set(item) => vec![(**item).clone()],
            Type::Maybe(inner) => vec![(**inner).clone()],
            Type::Dict(key, value) => vec![(**key).clone(), (**value).clone()],
            Type::Tuple(parts) => parts.clone(),
            Type::Rust(one) => one.stored.iter().map(|at| one.args[*at].clone()).collect(),

            Type::Class(name, args) => {
                let parts = self.parts.get(&name.path).cloned().unwrap_or_default();
                parts.into_iter().chain(args.iter().cloned()).collect()
            }
            Type::Enum(one) => self.parts.get(&one.name).cloned().unwrap_or_default(),
            _ => Vec::new(),
        }
    }
}

/// Whether a value is an error. Each that has one has it itself, and no pointer to it.
pub fn is_error(ty: &Type) -> bool {
    matches!(ty, Type::Class(name, _) if name.is_error)
}
