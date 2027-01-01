//! Which variables a value takes away or changes.

use std::collections::HashMap;

use crate::form::inline::values::does::{is_opening, itself, parts, Does, When};
use crate::form::inline::values::said::count_value;
use crate::form::rust::Expr;

/// Whether a value may change a variable that another one names.
pub fn changes_any(value: &Expr, other: &Expr) -> bool {
    let names = names_in(other);
    let changed = match value {
        Expr::BorrowMut(inner) => Some(&**inner),
        Expr::Method { on, name, .. }
            if itself(value, When::Early) == Does::Acts && !is_opening(name) =>
        {
            Some(&**on)
        }
        _ => None,
    };

    let is_named = |one: &Expr| matches!(one, Expr::Name(name) if names.contains_key(name));
    changed.is_some_and(is_named)
        || parts(value).is_none_or(|parts| parts.into_iter().any(|part| changes_any(part, other)))
}

/// The names in a value, and in the functions that it makes.
pub fn names_in(value: &Expr) -> HashMap<String, usize> {
    let mut names = HashMap::new();
    count_value(value, &mut names);
    names.extend(taken_along(value).into_iter().map(|name| (name, 1)));
    names
}

/// What the functions that a value makes may take along: every word in them.
fn taken_along(value: &Expr) -> Vec<String> {
    if !matches!(value, Expr::Stored { .. }) {
        return value.parts().into_iter().flatten().flat_map(taken_along).collect();
    }
    let text = format!("{value:?}");
    let words = text.split(|one: char| !one.is_alphanumeric() && one != '_');
    words.map(str::to_owned).collect()
}

/// Whether a value may take away a variable that another one names. A small value is only copied, but
/// nothing here says which ones are small.
pub fn gives_away(value: &Expr, other: &Expr) -> bool {
    takes_any(value, &names_in(other))
}

/// Whether one of these names stands in a value by itself, and not only to be looked at.
pub fn takes_any(value: &Expr, names: &HashMap<String, usize>) -> bool {
    let takes = |one: &Expr| takes_any(one, names);
    match value {
        Expr::Name(name) => names.contains_key(name),
        Expr::Stored { .. } => taken_along(value).iter().any(|name| names.contains_key(name)),
        Expr::Borrow(_) | Expr::BorrowMut(_) | Expr::Deref(_) | Expr::Format { .. } => false,
        Expr::Field { of, .. } => !matches!(&**of, Expr::Name(_)) && takes(of),

        Expr::Method { on, name, args } => {
            let may_take = itself(value, When::Early) == Does::Acts && !is_opening(name);
            let check = may_take || !matches!(&**on, Expr::Name(_));
            (check && takes(on)) || args.iter().any(takes)
        }

        Expr::Written(parts) => parts.iter().enumerate().any(|(at, part)| {
            let behind = parts.get(at + 1).and_then(|part| part.as_ref().ok());
            let is_looked_at = behind.is_some_and(|text| text.starts_with('.'));
            part.as_ref()
                .is_err_and(|one| !(is_looked_at && matches!(one, Expr::Name(_))) && takes(one))
        }),
        _ => value.parts().is_none_or(|parts| parts.into_iter().any(takes)),
    }
}
