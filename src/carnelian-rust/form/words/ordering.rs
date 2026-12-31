//! Directional comparisons. A collection asks for equality before it orders the first different pair.

use crate::form::rust::Expr;
use crate::program::Comparison;
use crate::types::Type;

/// Whether a comparison can call a user-defined method.
pub fn asks(ty: &Type) -> bool {
    ty.has(&|ty| matches!(ty, Type::Class(..) | Type::Enum(_) | Type::Param(_)))
}

/// One comparison of two items or keys, each behind a reference.
pub(super) fn ordered(ty: &Type, greatest: bool) -> Expr {
    let sign = if greatest { ">" } else { "<" };
    let test = test(ty, "a", "b", sign, true);
    let value =
        format!("if {test} {{ std::cmp::Ordering::Less }} else {{ std::cmp::Ordering::Equal }}");
    closure(value)
}

/// The single question a sort asks.
pub fn less(ty: &Type) -> Expr {
    closure(test(ty, "a", "b", "<", true))
}

/// The comparator's arguments have been evaluated in the caller.
fn closure(value: String) -> Expr {
    let value = Expr::Written(vec![Ok(value)]);
    Expr::Closure { params: vec!["a".into(), "b".into()], value: Box::new(value) }
}

/// A comparison written as an expression, on two snapshots or two tuples.
pub fn lexicographic(ty: &Type, op: Comparison, a: &Expr, b: &Expr) -> Option<Expr> {
    let sign = match op {
        Comparison::Less => "<",
        Comparison::Greater => ">",
        Comparison::LessOrEqual => "<=",
        Comparison::GreaterOrEqual => ">=",
        _ => return None,
    };
    if !matches!(ty, Type::Tuple(_) | Type::List(_)) || !asks(ty) {
        return None;
    }

    let answer = test(ty, "a", "b", sign, false);
    Some(Expr::Written(vec![
        Ok("{ let (a, b) = (".into()),
        Err(a.clone()),
        Ok(", ".into()),
        Err(b.clone()),
        Ok(format!("); {answer} }}")),
    ]))
}

/// Fields are visited in their written order. A shared list is opened only to take a snapshot.
fn test(ty: &Type, a: &str, b: &str, sign: &str, stored: bool) -> String {
    match ty {
        Type::Tuple(parts) => {
            let mut value = String::new();
            for (at, part) in parts.iter().enumerate() {
                let (left, right) = (format!("{a}.{at}"), format!("{b}.{at}"));
                let compare = test(part, &left, &right, sign, true);
                value += &format!("if {left} != {right} {{ {compare} }} else ");
            }
            format!("{value}{{ {} }}", sign.ends_with('='))
        }

        Type::List(item) => {
            let read = if stored { ".borrow().to_vec()" } else { "" };
            let compare = test(item, "x", "y", sign, true);
            format!(
                "{{ let (xs, ys) = (&{a}{read}, &{b}{read}); \
                xs.iter().zip(ys.iter()).find(|(x, y)| x != y)\
                .map_or_else(|| xs.len() {sign} ys.len(), |(x, y)| {compare}) }}"
            )
        }
        _ => format!("{a} {sign} {b}"),
    }
}
