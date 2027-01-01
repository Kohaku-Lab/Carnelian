//! The data types in the Rust of the project itself, as if another file of the program had declared them.

use std::collections::HashMap;

use crate::check::checker::{Checker, Head};
use crate::check::near::Exports;
use crate::imports::{Api, Data, Item, Shape};
use crate::program::{Mode, Param};
use crate::types::{Named, Size, Type};

/// What a type has to be able to do, as every class of a program can.
const NEEDED: [&str; 3] = ["std::clone::Clone", "std::fmt::Debug", "std::cmp::PartialEq"];

impl Checker {
    /// Registers the variants from a crate, retaining its Rust type and trait implementations.
    pub fn rust_variants(&mut self, path: &str) {
        let Some(ty) = self.type_at(path) else { return };
        let Some(Data::Variants(all)) = &ty.data else { return };
        let Some(gives) = self.rust_type(path, Vec::new()) else { return };
        if !matches!(gives, Type::Rust(_)) {
            return;
        }

        let parts = all.iter().flat_map(|(_, fields)| fields.iter().map(|(_, shape)| shape));
        let fields = parts.map(|part| match part {
            Shape::Maybe(inner) => inner.as_ref(),
            part => part,
        });

        let mut known: Known = fields
            .filter_map(|part| match part {
                Shape::Type(name, args) if args.is_empty() => {
                    Some((name.clone(), self.rust_type(name, vec![])?))
                }
                _ => None,
            })
            .collect();

        known.insert(path.to_owned(), gives.clone());
        let variants = all.iter().filter_map(|(name, parts)| {
            let params = parts.iter().map(|(n, s)| param(n, s, &known)).collect::<Option<_>>()?;
            let written =
                parts.iter().map(|(n, s)| written(n, s, &known)).collect::<Option<_>>()?;
            let head =
                Head { params, written, gives: gives.clone(), is_class: true, ..Head::default() };
            Some((name.clone(), head))
        });
        let heads = variants.collect();
        self.variants.insert(path.to_owned(), heads);
    }
}

/// The types whose parts are known so far, by their paths.
type Known = HashMap<String, Type>;

impl Exports {
    /// The types of the project that hold nothing but what the language knows, and the other names for types.
    pub fn of_rust(api: &Api) -> Self {
        let has = |path: &str, of: &str| {
            let is_it = |one: &Shape| matches!(one, Shape::Type(own, args) if own == path && args.is_empty());
            api.impls.iter().any(|one| one.of == of && is_it(&one.target))
        };
        let types = api.items.iter().filter_map(|(path, item)| match item {
            Item::Type(one) if one.lifetimes == 0 && *path == one.path => {
                Some((path, one.data.as_ref()?))
            }
            _ => None,
        });

        // An error is raised, and not kept like a value.
        let is_data =
            |path: &str| NEEDED.iter().all(|of| has(path, of)) && !has(path, "std::error::Error");
        let mut all: Vec<(&String, &Data)> = types.filter(|(path, _)| is_data(path)).collect();
        let known = known_of(&mut all, &has);

        let mut made = Exports::default();
        for (path, data) in all {
            made.declare(path, data, &known);
            if has(path, "std::cmp::Eq") {
                made.declared_eq.insert(path.clone());
            }
            if has(path, "std::marker::Copy") {
                made.copied.insert(path.clone());
            }
        }

        for (path, item) in &api.items {
            if let Item::Alias(shape) = item {
                made.types.extend(type_of(shape, &known).map(|ty| (path.clone(), ty)));
            }
        }
        made
    }

    /// Notes a struct as a class, and an enum as one.
    fn declare(&mut self, path: &str, data: &Data, known: &Known) {
        let gives = known[path].clone();
        let head = |parts: &[(String, Shape)]| Head {
            params: parts.iter().filter_map(|(name, shape)| param(name, shape, known)).collect(),
            written: parts.iter().filter_map(|(name, shape)| written(name, shape, known)).collect(),
            gives: gives.clone(),
            is_class: true,
            ..Head::default()
        };

        match data {
            Data::Fields(fields) => {
                self.heads.insert(path.to_owned(), head(fields));
                self.classes.insert(path.to_owned());
                self.open_classes.insert(path.to_owned(), Vec::new());
            }

            Data::Variants(variants) => {
                let heads = variants.iter().map(|(name, parts)| (name.clone(), head(parts)));
                self.variants.insert(path.to_owned(), heads.collect());

                if let Type::Enum(one) = &gives {
                    self.enums.insert(path.to_owned(), (**one).clone());
                }
            }
        }
    }
}

/// What these types are to a program. Those that hold something without words are taken out.
fn known_of(all: &mut Vec<(&String, &Data)>, has: &dyn Fn(&str, &str) -> bool) -> Known {
    let mut known: Known =
        all.iter().map(|(path, data)| (path.to_string(), first(path, data, has))).collect();

    // One may hold another, so this is asked until nothing changes.
    loop {
        let before = (known.clone(), all.len());
        all.retain(|(_, data)| parts_of(data).iter().all(|one| type_of(one, &known).is_some()));
        known.retain(|path, _| all.iter().any(|(one, _)| *one == path));

        for (path, data) in all.iter() {
            let parts: Vec<Type> =
                parts_of(data).iter().filter_map(|one| type_of(one, &known)).collect();

            if let Some(Type::Enum(one)) = known.get_mut(*path) {
                one.can_change |= parts.iter().any(Type::can_change);
                one.is_key &= parts.iter().all(Type::is_key);
                one.is_plain &= parts.iter().all(Type::is_plain);
            }
        }

        if (&before.0, before.1) == (&known, all.len()) {
            return known;
        }
    }
}

/// A type before anything is known about its parts.
fn first(path: &str, data: &Data, has: &dyn Fn(&str, &str) -> bool) -> Type {
    let name = path.to_owned();
    match data {
        Data::Fields(_) => {
            let id = crate::types::ClassName::of(path, false, &Default::default());
            Type::Class(id, Vec::new())
        }

        Data::Variants(_) => Type::Enum(Box::new(Named {
            members: Vec::new(),
            is_key: has(path, "std::hash::Hash") && has(path, "std::cmp::Eq"),
            is_plain: has(path, "std::marker::Copy"),
            can_change: false,
            name,
        })),
    }
}

/// The shapes of everything that a type holds.
fn parts_of(data: &Data) -> Vec<&Shape> {
    match data {
        Data::Fields(fields) => fields.iter().map(|(_, one)| one).collect(),
        Data::Variants(all) => {
            all.iter().flat_map(|(_, parts)| parts.iter().map(|(_, one)| one)).collect()
        }
    }
}

/// The type of a field, just as Rust holds it. Nothing for what the language would hold in another way.
pub(crate) fn type_of(shape: &Shape, known: &Known) -> Option<Type> {
    let one = |shape: &Shape| type_of(shape, known);
    Some(match shape {
        Shape::Bool => Type::Bool,
        Shape::Float => Type::Float,
        Shape::SmallFloat => Type::Sized(Size::F32),
        Shape::Int(name) if name == "i64" => Type::Int,
        Shape::Int(name) => Type::Sized(Size::named(name)?),
        Shape::OwnText => Type::Str,
        Shape::OwnBytes => Type::Bytes,

        Shape::List(item) => {
            let item = one(item)?;
            let data = match item {
                Type::Class(..) | Type::List(_) => Type::Own(Box::new(item)),
                Type::Rust(ref one) if one.can_change => Type::Own(Box::new(item)),
                _ => item,
            };
            Type::List(Box::new(data))
        }

        Shape::Maybe(inner) => match one(inner)? {
            Type::Maybe(_) => return None,
            ty => ty.or_none(),
        },
        Shape::Tuple(parts) => Type::Tuple(parts.iter().map(one).collect::<Option<_>>()?),
        Shape::Type(path, args) if args.is_empty() => known.get(path)?.clone(),
        _ => return None,
    })
}

/// A field as a class has it.
fn param(name: &str, shape: &Shape, known: &Known) -> Option<Param> {
    let (mode, ty, name) = (Mode::Read, type_of(shape, known)?, name.to_owned());
    Some(Param {
        mode,
        passing: Default::default(),
        name,
        ty,
        is_open: false,
        is_view: false,
        boxed: false,
        default: None,
        span: None,
    })
}

/// How a message writes a field. One of a tuple has no name.
fn written(name: &str, shape: &Shape, known: &Known) -> Option<String> {
    let ty = type_of(shape, known)?;
    match name.starts_with(|one: char| one.is_ascii_digit()) {
        true => Some(ty.to_string()),
        false => Some(format!("{name}: {ty}")),
    }
}
