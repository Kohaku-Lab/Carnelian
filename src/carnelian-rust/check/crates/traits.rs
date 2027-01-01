//! Which types have a trait of Rust, as far as the crates say it.

use std::iter::once;

use crate::check::checker::Checker;
use crate::imports::{Api, Impl, Open, Shape, BYTE_LIKE, PATH_LIKE, STANDARD};
use crate::types::{Chosen, Foreign, Type};

/// The trait that every value of a program has, unless something of a crate is in it.
pub const CLONE: &str = "std::clone::Clone";
/// Those that threads ask for.
const THREADS: [&str; 2] = ["std::marker::Send", "std::marker::Sync"];
/// How deep a rule may ask for another one.
pub(super) const DEEP: usize = 8;
/// The mark of an open type whose references may be `&str`.
pub const UNSIZED: &str = "?Sized";

impl Checker {
    /// What a crate offers, or what Rust brings along.
    pub fn api(&self, name: &str) -> Option<&Api> {
        match name {
            STANDARD => Some(Api::standard()),
            _ => self.apis.get(name)?.as_ref().ok(),
        }
    }

    /// Everything that is known about crates here.
    pub(super) fn all_apis(&self) -> impl Iterator<Item = &Api> {
        once(Api::standard()).chain(self.apis.values().filter_map(|one| one.as_ref().ok()))
    }

    /// Whether a value of this type, as somebody owns it, has a trait of Rust.
    pub fn has_rust_trait(&self, ty: &Type, of: &str) -> bool {
        self.has_it(ty.held(), self.trait_path(of), DEEP)
    }

    /// The same, where at most `deep` rules may still ask for others.
    fn has_it(&self, ty: &Type, of: &str, deep: usize) -> bool {
        if of == UNSIZED || of == "std::marker::Sized" || *ty == Type::Broken {
            return true;
        }
        if of == "'static" {
            return ty.foreign_in(|one| one.borrows).is_none() && !matches!(ty, Type::Param(_));
        }
        if let Type::Param(one) = ty {
            let own = one.traits.iter().any(|own| own.strip_prefix("::") == Some(of));
            return own || of == CLONE || is_of_open(&one.can, of);
        }

        if let Some(key) = ty.key() {
            let derived = self.derived_traits.get(key).is_some_and(|all| all.contains(of));
            if derived || self.kept.get(key).is_some_and(|all| all.contains(&format!("::{of}"))) {
                return true;
            }
        }

        // What Rust itself knows about the types that the language has.
        if let Some(has_it) = self.of_itself(ty, of, deep) {
            return has_it;
        }
        deep > 0 && self.rule_for(ty, of, deep).is_some()
    }

    /// The rule by which a type has a trait, with what its open types are.
    pub(super) fn rule_for(&self, ty: &Type, of: &str, deep: usize) -> Option<(&Impl, Chosen)> {
        let mut rules = self.all_apis().flat_map(|api| &api.impls).filter(|one| one.of == of);
        rules.find_map(|one| {
            let mut chosen = Chosen::new();
            let binary = Impl::binary(of);
            let has_all = fits(&one.target, ty, &mut chosen)
                && (!binary || fits(one.item.as_ref()?, ty, &mut chosen))
                && self.resolve_bounds(&one.open, &mut chosen, deep - 1).is_ok()
                && self.meets(&one.open, &chosen, deep);
            has_all.then_some((one, chosen))
        })
    }

    /// Whether the types that were chosen have what a rule asks of them.
    pub(super) fn meets(&self, open: &[Open], chosen: &Chosen, deep: usize) -> bool {
        open.iter().all(|one| {
            let Some(ty) = chosen.get(&one.name) else { return false };
            one.traits.iter().all(|of| self.has_it(ty, of, deep - 1))
        })
    }

    /// Whether a type of the language has a trait that Rust knows by itself. Nothing for other traits.
    fn of_itself(&self, ty: &Type, of: &str, deep: usize) -> Option<bool> {
        let all =
            |parts: &[&Type]| deep > 0 && parts.iter().all(|one| self.has_it(one, of, deep - 1));
        let is_general = of == CLONE || of == "std::fmt::Debug" || THREADS.contains(&of);

        Some(match (of, ty) {
            _ if Self::serde_trait(of) => return self.serde_type(ty, of, &all),
            (PATH_LIKE, Type::Rust(one)) => one.path.starts_with("std::path::Path"),
            (PATH_LIKE, ty) => *ty == Type::Str,
            (BYTE_LIKE, ty) => matches!(ty, Type::Str | Type::Bytes),
            (_, Type::Rust(_)) => return None,
            (_, Type::Any(..) | Type::Function(_)) => of == CLONE || of == "std::fmt::Debug",
            _ if is_general => all(&parts_of(ty)),

            ("std::cmp::PartialEq", ty) => self.has_equal(ty),
            ("std::cmp::Eq", ty) => self.has_eq(ty),
            ("std::hash::Hash", ty) => self.has_key(ty),
            ("std::cmp::PartialOrd", Type::Float | Type::Distinct(..)) => true,
            ("std::cmp::PartialOrd" | "std::cmp::Ord", ty) => ty.is_key() && ty.has_order(),
            ("std::fmt::Display" | "std::string::ToString", ty) => {
                matches!(ty, Type::Int | Type::Float | Type::Bool | Type::Str | Type::Distinct(..))
            }

            ("std::marker::Copy", ty) => self.has_copy(ty),
            ("std::default::Default", ty) => {
                !matches!(ty.bare(), Type::Class(..) | Type::Enum(_))
                    || matches!(ty, Type::Maybe(_))
            }
            _ => return None,
        })
    }

    /// The Rust representation that meets all the requested bounds.
    pub fn given_as(&self, ty: &Type, traits: &[String]) -> Option<Shape> {
        if traits.iter().all(|of| self.has_rust_trait(ty, of)) {
            return Some(shape_of(ty));
        }

        let has = |shape: &Shape| {
            let is_rule = |one: &Impl, of: &str| one.of == of && one.target == *shape;
            traits.iter().all(|of| {
                let is_there =
                    self.all_apis().flat_map(|api| &api.impls).any(|one| is_rule(one, of));
                is_there || [CLONE, THREADS[0], THREADS[1], UNSIZED].contains(&of.as_str())
            })
        };

        let kinds: Vec<Shape> = match ty {
            Type::Str => vec![Shape::Text],
            Type::Bytes => vec![Shape::Bytes],
            Type::Int => ["usize", "u64", "i32", "u32", "u8", "i16", "u16", "i8", "isize"]
                .map(|name| Shape::Int(name.to_owned()))
                .into(),
            Type::Float => vec![Shape::SmallFloat],
            _ => Vec::new(),
        };

        let mut fitting = kinds.into_iter().filter(has);
        let first = fitting.next();
        first.filter(|_| fitting.next().is_none())
    }

    /// What a value stands for when a method is not its own, as a `PathBuf` does for a `Path`.
    pub fn stands_for_type(&self, ty: &Type) -> Option<Foreign> {
        let (rule, chosen) = self.rule_for(ty, "std::ops::Deref", DEEP)?;
        match self.type_of_shape(rule.item.as_ref()?, &chosen)? {
            Type::Rust(one) => Some(*one),
            _ => None,
        }
    }

    /// What a type can be made of by `From`: a text where that is one of several.
    pub fn made_from(&self, path: &str) -> Option<Shape> {
        let is_it = |one: &&Impl| {
            let is_target =
                matches!(&one.target, Shape::Type(of, args) if of == path && args.is_empty());
            one.of == "std::convert::From" && is_target
        };
        let rules = self.all_apis().flat_map(|api| &api.impls).filter(is_it);
        let sources: Vec<&Shape> = rules.filter_map(|one| one.item.as_ref()).collect();

        let texts = [Shape::Text, Shape::OwnText];
        let text = texts.iter().find(|text| sources.contains(text));
        match (text, sources.as_slice()) {
            (Some(text), _) => Some(text.clone()),
            (None, [only]) => Some((*only).clone()),
            _ => None,
        }
    }

    /// What a value of a type gives when it is gone through, if it is an iterator of a crate.
    pub fn item_shape(&self, ty: &Type) -> Option<Shape> {
        let Type::Rust(_) = ty else { return None };
        let (rule, chosen) = self.rule_for(ty, "std::iter::Iterator", DEEP)?;
        Some(with_types(rule.item.as_ref()?, &chosen))
    }

    /// The paths of the traits that the type of a crate has.
    pub fn traits_of(&self, one: &Foreign) -> Vec<String> {
        let ty = Type::Rust(Box::new(one.clone()));
        let rules = self.all_apis().flat_map(|api| &api.impls);
        let own = rules.filter(|r| matches!(&r.target, Shape::Type(p, _) if *p == one.path));

        let imported = self.taken.keys().filter_map(|name| self.taken_trait(name));
        let direct = own.map(|rule| rule.of.as_str());
        let mut found: Vec<String> = Vec::new();
        for path in imported.chain(direct) {
            if !found.iter().any(|seen| seen == path) && self.has_rust_trait(&ty, path) {
                found.push(path.to_owned());
            }
        }

        if self.has_rust_trait(&ty, "std::fmt::Display") {
            found.push("std::string::ToString".to_owned());
        }
        found
    }
}

/// Whether what a program says about an open type gives it a trait of Rust.
fn is_of_open(can: &crate::types::Can, of: &str) -> bool {
    match of {
        "std::cmp::PartialEq" => can.equal,
        "std::cmp::Eq" | "std::hash::Hash" => can.key,
        "std::cmp::PartialOrd" => can.order,
        _ => false,
    }
}

/// The types that a value of the language is made of.
fn parts_of(ty: &Type) -> Vec<&Type> {
    match ty {
        Type::List(one) | Type::Set(one) | Type::Maybe(one) => vec![one],
        Type::Dict(key, value) => vec![key, value],
        Type::Tuple(parts) | Type::Class(_, parts) => parts.iter().collect(),
        _ => Vec::new(),
    }
}

/// Whether a value of this type is what a rule is for. Notes what its open types are.
pub fn fits(rule: &Shape, ty: &Type, chosen: &mut Chosen) -> bool {
    match (rule, ty) {
        (Shape::Open(name), ty) => chosen.entry(name.clone()).or_insert_with(|| ty.clone()) == ty,
        (Shape::Nothing, Type::Tuple(parts)) => parts.is_empty(),
        (Shape::Tuple(rules), Type::Tuple(parts)) => all_fit(rules, parts, chosen),
        (Shape::Type(path, args), Type::Rust(one)) => {
            *path == one.path && all_fit(args, &one.args, chosen)
        }

        (Shape::Text, Type::Rust(one)) => one.path == "&str",
        (Shape::Bytes, Type::Rust(one)) => one.path == "&[u8]",
        (Shape::List(rule), Type::List(item)) => fits(rule, item, chosen),
        (Shape::Maybe(rule), Type::Maybe(inner)) => fits(rule, inner, chosen),
        (Shape::Function(rule), Type::Function(one)) => {
            let takes = rule.takes.iter().zip(&one.takes);
            rule.takes.len() == one.takes.len()
                && takes.into_iter().all(|(rule, one)| fits(&rule.clone().owned(), &one.ty, chosen))
                && fits(&rule.gives, &one.gives, chosen)
        }

        (Shape::Int(name), Type::Int) => name == "i64",
        (Shape::Int(name), Type::Sized(size)) => name == size.name(),
        _ => matches!(
            (rule, ty),
            (Shape::Nothing, Type::None)
                | (Shape::Bool, Type::Bool)
                | (Shape::Float, Type::Float)
                | (Shape::OwnText, Type::Str)
                | (Shape::OwnBytes, Type::Bytes)
        ),
    }
}

/// Whether each value is what the rule at its place is for.
fn all_fit(rules: &[Shape], types: &[Type], chosen: &mut Chosen) -> bool {
    rules.len() == types.len() && rules.iter().zip(types).all(|(rule, ty)| fits(rule, ty, chosen))
}

/// What Rust has for a type of the language. One that only a program knows is as good as an open one.
pub fn shape_of(ty: &Type) -> Shape {
    match ty {
        Type::Int => Shape::Int("i64".to_owned()),
        Type::Sized(size) if size.is_float() => Shape::SmallFloat,
        Type::Sized(size) => Shape::Int(size.name().to_owned()),
        Type::Float => Shape::Float,
        Type::Bool => Shape::Bool,
        Type::Str => Shape::OwnText,
        Type::Bytes => Shape::OwnBytes,
        Type::None => Shape::Nothing,
        Type::Tuple(parts) if parts.is_empty() => Shape::Nothing,

        Type::List(item) => Shape::List(Box::new(shape_of(item))),
        Type::Maybe(inner) => Shape::Maybe(Box::new(shape_of(inner))),
        Type::Tuple(parts) => Shape::Tuple(parts.iter().map(shape_of).collect()),
        Type::Rust(one) if one.path == "&[u8]" => Shape::Bytes,
        Type::Rust(one) if one.path == "&str" => Shape::Text,
        Type::Rust(one) => Shape::Type(one.path.clone(), one.args.iter().map(shape_of).collect()),

        Type::Function(one) => super::calls::function_shape(one),
        other => Shape::Open(other.to_string()),
    }
}

/// A shape with what was chosen for its open types.
pub fn with_types(shape: &Shape, chosen: &Chosen) -> Shape {
    shape.mapped(&mut |one| match &one {
        Shape::Open(name) => chosen.get(name).map_or(one.clone(), shape_of),
        Shape::OpenRef(name) => match chosen.get(name) {
            Some(ty) => Shape::Seen(Box::new(shape_of(ty))),
            None => one,
        },
        _ => one,
    })
}
