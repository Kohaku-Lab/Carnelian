//! Whether cases take every value, and whether one of them is ever reached.
//!
//! A row is the cases for several values side by side. The first value is made in one of finitely many
//! ways as far as the rows can tell; for each of them, what remains of the rows is asked again.

use std::collections::{BTreeSet, HashMap};

use crate::check::cases::objects::Object;
use crate::check::checker::Checker;
use crate::program::Case;
use crate::types::Type;

/// The constructors and class hierarchy visible to this match.
pub struct Variants<'a> {
    pub enums: HashMap<String, Vec<(String, Vec<Type>)>>,
    pub checker: &'a Checker,
}

/// A way to make a value.
#[derive(Clone, Debug, PartialEq)]
enum Way {
    True,
    False,
    Nothing,
    Some,
    /// The only way there is, as for a tuple.
    Only,
    /// The only constructor of a Rust tuple struct and its field types.
    Wrapped(String, Vec<Type>),
    /// The class and fields tested by one alternative.
    Object(Object),
    /// One of an enum, with the number of its parts.
    Variant(String, usize),
    /// A number or a text that a case names, as it is written.
    Written(String),
    /// A list with this many items.
    Items(usize),
    /// A list with this many items or more, which no case tells from each other.
    Many(usize),
    /// Every value that no case names.
    Other,
}

/// Cases for several values side by side.
type Row<'a> = Vec<&'a Case>;

/// A value of type `ty` that none of these cases takes, as a case for it.
pub fn left_out(cases: Vec<&Case>, ty: &Type, variants: &Variants) -> Option<String> {
    let rows = cases.into_iter().map(|case| vec![case]).collect();
    missing(rows, vec![&Case::Any], std::slice::from_ref(ty), variants)
        .map(|mut left| left.remove(0))
}

/// Whether there is a value for `case` that none of those `before` it takes. Every side of a `|` has to
/// have one.
pub fn is_reached(before: Vec<&Case>, case: &Case, ty: &Type, variants: &Variants) -> bool {
    let sides = match case {
        Case::Either(all) => all.iter().collect(),
        case => vec![case],
    };

    let mut rows: Vec<Row> = before.into_iter().map(|case| vec![case]).collect();
    sides.into_iter().all(|side| {
        let is_new = unknown(side)
            || missing(rows.clone(), vec![side], std::slice::from_ref(ty), variants).is_some();
        rows.push(vec![side]);
        is_new
    })
}

/// A comparison with no known result can neither prove coverage nor be diagnosed as redundant.
fn unknown(case: &Case) -> bool {
    matches!(case, Case::Compared { key: None, .. } | Case::Invalid)
        || case.children().into_iter().any(unknown)
}

/// Values of these types, one for each, that `want` takes and no row does.
fn missing(rows: Vec<Row>, want: Row, types: &[Type], variants: &Variants) -> Option<Vec<String>> {
    let Some((first, others)) = types.split_first() else {
        return rows.is_empty().then(Vec::new);
    };

    for way in ways(&rows, &want, first, variants) {
        let parts = parts_of(&way, first, variants);
        let types: Vec<Type> = parts.iter().chain(others).cloned().collect();
        let left: Vec<Row> = rows.iter().flat_map(|row| made(row, &way, parts.len())).collect();

        for want in made(&want, &way, parts.len()) {
            if let Some(mut found) = missing(left.clone(), want, &types, variants) {
                let others = found.split_off(parts.len());
                let mut all = vec![say(&way, &found, first)];
                all.extend(others);
                return Some(all);
            }
        }
    }
    None
}

/// A single constructor known from the patterns alone.
fn only_way(rows: &[Row], want: &Row) -> Option<Way> {
    // Where no case looks at it, all values are the same. That also ends at a type that holds itself.
    let mut is_looked_at = false;
    let mut wrapper = None;
    for row in rows.iter().chain([want]) {
        each_side(row[0], &mut |case| match case {
            Case::Wrapped { name, types, .. } => {
                wrapper = Some(Way::Wrapped(name.clone(), types.clone()))
            }
            Case::Any | Case::Name(_) => (),
            _ => is_looked_at = true,
        });
    }

    wrapper.or_else(|| (!is_looked_at).then_some(Way::Other))
}

/// The ways to make the first value of these rows.
fn ways(rows: &[Row], want: &Row, ty: &Type, variants: &Variants) -> Vec<Way> {
    if let Some(only) = only_way(rows, want) {
        return vec![only];
    }

    match ty {
        Type::Bool => return vec![Way::True, Way::False],
        Type::Maybe(_) => return vec![Way::Nothing, Way::Some],
        Type::Tuple(_) => return vec![Way::Only],

        Type::Class(..) => {
            let mut ways = Vec::new();
            each_side(want[0], &mut |part| {
                let choices = ty.alternatives().unwrap_or_else(|| std::slice::from_ref(ty));
                let objects =
                    choices.iter().filter_map(|one| Object::of(variants.checker, one, part));
                ways.extend(objects.map(Way::Object));
            });
            return ways;
        }

        Type::Enum(_) | Type::Rust(_) if variants_of(ty, variants).is_some() => {
            let all = variants_of(ty, variants).into_iter().flatten();
            return all
                .map(|(name, parts)| {
                    if name.is_empty() {
                        Way::Other
                    } else {
                        Way::Variant(name.clone(), parts.len())
                    }
                })
                .collect();
        }

        _ => {}
    }

    lengths_and_literals(rows, want, ty)
}

/// The lengths or literal values that the patterns distinguish.
fn lengths_and_literals(rows: &[Row], want: &Row, ty: &Type) -> Vec<Way> {
    let mut named = BTreeSet::new();
    let mut longest = None;
    for row in rows.iter().chain([want]) {
        each_side(row[0], &mut |case| match case {
            Case::List { before, after, .. } => {
                longest = longest.max(Some(before.len() + after.len()));
            }
            case => named.extend(written(case)),
        });
    }

    if let (Type::List(_), Some(longest)) = (ty, longest) {
        return (0..=longest).map(Way::Items).chain([Way::Many(longest + 1)]).collect();
    }
    named.into_iter().map(Way::Written).chain([Way::Other]).collect()
}

/// The variants of an enum from a source file or a Rust crate.
fn variants_of<'a>(ty: &Type, variants: &'a Variants) -> Option<&'a Vec<(String, Vec<Type>)>> {
    match ty {
        Type::Enum(of) => variants.enums.get(&of.name),
        Type::Rust(of) => variants.enums.get(&of.path),
        _ => None,
    }
}

/// Calls `see` with a case, or with each side of one that has several.
fn each_side<'a>(case: &'a Case, see: &mut impl FnMut(&'a Case)) {
    match case {
        Case::Either(all) => all.iter().for_each(|one| each_side(one, see)),
        Case::As(inner, _) => each_side(inner, see),
        case => see(case),
    }
}

/// A number or a text of a case, as it is written.
fn written(case: &Case) -> Option<String> {
    match case {
        Case::Compared { key, .. } => key.clone(),
        Case::Int(number) => Some(number.to_string()),
        Case::Float(number) => Some(format!("{:?}", number + 0.0)),
        Case::Text(text) => Some(format!("{text:?}")),
        Case::Bytes(bytes) => Some(format!("{bytes:?}")),
        _ => None,
    }
}

/// The types of the parts that a value has that is made like this.
fn parts_of(way: &Way, ty: &Type, variants: &Variants) -> Vec<Type> {
    match (way, ty) {
        (Way::Some, Type::Maybe(inner)) => vec![(**inner).clone()],
        (Way::Object(object), _) => object.types(),
        (Way::Only, Type::Tuple(parts)) | (Way::Wrapped(_, parts), _) => parts.clone(),
        (Way::Variant(name, _), _) => {
            let mut all = variants_of(ty, variants).into_iter().flatten();
            all.find(|(one, _)| one == name).map_or(Vec::new(), |(_, parts)| parts.clone())
        }
        (Way::Items(count) | Way::Many(count), Type::List(item)) => vec![(**item).clone(); *count],
        _ => vec![],
    }
}

/// What remains of a row for values of which the first is made like this, with `count` parts.
fn made<'a>(row: &Row<'a>, way: &Way, count: usize) -> Vec<Row<'a>> {
    let mut found = Vec::new();

    each_side(row[0], &mut |case| {
        let parts: Option<Row<'a>> = match (case, way) {
            (Case::Any | Case::Name(_), _) => Some(vec![&Case::Any; count]),
            (Case::Bool(true), Way::True) | (Case::Bool(false), Way::False) => Some(vec![]),
            (Case::Nothing, Way::Nothing) => Some(vec![]),
            (Case::Some(inner), Way::Some) => Some(vec![inner]),

            (Case::Object { target, fields }, Way::Object(object)) => {
                object.parts(target.as_ref(), fields)
            }
            (Case::Tuple(parts), Way::Only) | (Case::Wrapped { parts, .. }, Way::Wrapped(..)) => {
                Some(parts.iter().collect())
            }
            (Case::Variant { name, parts, .. }, Way::Variant(one, _)) if name == one => {
                Some(parts.iter().collect())
            }

            (Case::List { before, rest, after }, Way::Items(_) | Way::Many(_)) => {
                let named = before.len() + after.len();
                let fits = match rest {
                    Some(_) => named <= count,
                    None => named == count && *way == Way::Items(count),
                };
                fits.then(|| {
                    let between = vec![&Case::Any; count - named];
                    before.iter().chain(between).chain(after).collect()
                })
            }

            (case, Way::Written(text)) if written(case).as_ref() == Some(text) => Some(vec![]),
            _ => None,
        };

        if let Some(mut parts) = parts {
            parts.extend(&row[1..]);
            found.push(parts);
        }
    });
    found
}

/// A value that is made like this, as a case for it.
fn say(way: &Way, parts: &[String], ty: &Type) -> String {
    match way {
        Way::True => "True".to_owned(),
        Way::False => "False".to_owned(),
        Way::Nothing => "None".to_owned(),
        Way::Some => match parts[0].as_str() {
            "_" => "found".to_owned(),
            part => part.to_owned(),
        },

        Way::Wrapped(name, _) => format!("{name}({})", parts.join(", ")),
        Way::Only if parts.len() == 1 => format!("({},)", parts[0]),
        Way::Only => format!("({})", parts.join(", ")),
        Way::Variant(name, 0) if ty.union().is_none() => format!("{ty}.{name}"),
        Way::Variant(name, _) => {
            let head = match ty.union() {
                Some(one) => one.members.iter().find(|ty| ty.tag() == *name).unwrap().to_string(),
                None => format!("{ty}.{name}"),
            };
            format!("{head}({})", parts.join(", "))
        }

        Way::Written(text) => text.clone(),
        Way::Items(_) => format!("[{}]", parts.join(", ")),
        Way::Many(_) => {
            let all: Vec<&str> = parts.iter().map(String::as_str).chain(["*_"]).collect();
            format!("[{}]", all.join(", "))
        }
        Way::Object(_) | Way::Other => "_".to_owned(),
    }
}
