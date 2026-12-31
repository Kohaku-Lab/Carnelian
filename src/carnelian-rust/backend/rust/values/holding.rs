//! Values that hold others.

use crate::backend::rust::values::value::{list, value};
use crate::form::rust::Expr;

/// The text of a value that holds others.
pub fn of_items(one: &Expr) -> String {
    match one {
        Expr::Invoke { function, args } => match &**function {
            // Only a field needs brackets, since it could be a method.
            Expr::Name(name) if !name.contains('.') => format!("{name}({})", list(args)),
            Expr::Help { .. } | Expr::Call { .. } => {
                format!("{}({})", value(function, 0), list(args))
            }
            function => format!("({})({})", value(function, 0), list(args)),
        },

        Expr::Stored { function, ty } => {
            let mut text = value(function, 0);
            if matches!(**function, Expr::Closure { .. } | Expr::Function { .. }) {
                text.insert_str(0, "move ");
            }

            match ty {
                Some(ty) => format!("std::sync::Arc::new({text}) as {ty}"),
                None => text,
            }
        }

        Expr::NoItems => "Vec::new()".to_owned(),
        Expr::NoItemsOf(ty) => format!("Vec::<{ty}>::new()"),
        Expr::Items(items) => format!("vec![{}]", list(items)),
        Expr::Filled { item, count } => format!("vec![{}; {count}]", value(item, 0)),
        Expr::Array(items) => format!("[{}]", list(items)),

        Expr::Tuple(parts) if parts.len() == 1 => format!("({},)", list(parts)),
        Expr::Tuple(parts) => format!("({})", list(parts)),

        Expr::Record { name, fields } if fields.is_empty() => name.clone(),
        // The parts of a tuple have numbers.
        Expr::Record { name, fields } if fields[0].0 == "0" => {
            let parts: Vec<String> = fields.iter().map(|(_, given)| value(given, 0)).collect();
            format!("{name}({})", parts.join(", "))
        }

        Expr::Record { name, fields } => {
            let fields = fields.iter().map(|(field, given)| match value(given, 0) {
                given if given == *field => given,
                given => format!("{field}: {given}"),
            });
            format!("{name} {{ {} }}", fields.collect::<Vec<_>>().join(", "))
        }
        _ => of_keys(one),
    }
}

/// The text of a dict or a set.
fn of_keys(one: &Expr) -> String {
    match one {
        Expr::NoEntries => "carnelian_std::Dict::new()".to_owned(),
        Expr::NoEntriesOf(types) => format!("carnelian_std::Dict::<{types}>::new()"),
        Expr::Entries(entries) => {
            let entries =
                entries.iter().map(|(key, one)| format!("({}, {})", value(key, 0), value(one, 0)));
            format!("carnelian_std::Dict::from([{}])", entries.collect::<Vec<_>>().join(", "))
        }

        Expr::NoMembers => "carnelian_std::Set::new()".to_owned(),
        Expr::NoMembersOf(ty) => format!("carnelian_std::Set::<{ty}>::new()"),
        Expr::Members(items) => format!("carnelian_std::Set::from([{}])", list(items)),
        _ => unreachable!("only values that hold others come here"),
    }
}

/// The type of something empty that says it, and how it is made without it.
pub fn of_nothing(one: &Expr) -> Option<(String, &'static str)> {
    match one {
        Expr::NoItemsOf(ty) => Some((format!("Vec<{ty}>"), "Vec::new()")),
        Expr::NoEntriesOf(ty) => {
            Some((format!("carnelian_std::Dict<{ty}>"), "carnelian_std::Dict::new()"))
        }
        Expr::NoMembersOf(ty) => {
            Some((format!("carnelian_std::Set<{ty}>"), "carnelian_std::Set::new()"))
        }
        _ => None,
    }
}
