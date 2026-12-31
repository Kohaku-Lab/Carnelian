//! Which lines run nothing of the program and change nothing.

use std::collections::HashSet;

use crate::form::inline::{does, itself, Does, When};
use crate::form::rust::{Expr, Helper, Stmt, StmtKind};
use crate::form::tidy::going::each_block;

/// Types whose values are shown and compared without a line of the program.
const PLAIN: [&str; 14] = [
    "&str", "String", "bool", "f32", "f64", "i16", "i32", "i64", "i8", "u16", "u32", "u64", "u8",
    "usize",
];

/// Helpers that work with plain values only, besides those that change nothing.
const STILL_HELPERS: [Helper; 4] =
    [Helper::BoolText, Helper::Count, Helper::Fit, Helper::FloatText];

/// The names that lines give to plain values.
pub fn plain_names(lines: &mut Vec<Stmt>) -> HashSet<String> {
    let mut found = HashSet::new();
    each_block(lines, &mut |lines| {
        for line in lines {
            if let StmtKind::Let { name, ty: Some(ty), .. } = &line.kind {
                if PLAIN.contains(&ty.as_str()) {
                    found.insert(name.clone());
                }
            }
        }
    });
    found
}

/// The end of the lines from here on that run nothing of the program and change nothing.
pub fn still_until(lines: &[Stmt], from: usize, plain: &HashSet<String>) -> usize {
    let is_still = |line: &Stmt| match &line.kind {
        StmtKind::Let { mutable: false, value: Some(value), .. } => is_still(value, plain),
        _ => false,
    };
    let end = from + lines[from..].iter().take_while(|line| is_still(line)).count();

    // The last one may show what the others read, or work with it.
    let is_end = lines.get(end).is_some_and(|line| match &line.kind {
        StmtKind::Value(value) | StmtKind::Last(value) | StmtKind::Return(Some(value)) => {
            is_apart(value) && is_still_or_shown(value, plain)
        }
        _ => false,
    });
    end + usize::from(is_end && end > from)
}

/// Whether a value leads into nothing that is open.
fn is_apart(value: &Expr) -> bool {
    match value {
        Expr::Format { .. } | Expr::Binary { .. } => true,
        Expr::Written(parts) => {
            matches!(parts.last(), Some(Ok(text)) if text.ends_with(')') || text.ends_with("i64"))
                && parts.iter().flatten().any(|text| text.starts_with("(crn::int("))
        }
        _ => false,
    }
}

/// Whether a value is still, or shows plain values.
fn is_still_or_shown(value: &Expr, plain: &HashSet<String>) -> bool {
    match value {
        Expr::Format { args, .. } => args.iter().all(|arg| is_shown(arg, plain)),
        value => is_still(value, plain),
    }
}

/// Whether a value is shown without a line of the program.
fn is_shown(value: &Expr, plain: &HashSet<String>) -> bool {
    match value {
        Expr::Name(name) => plain.contains(name),
        Expr::Int(_) | Expr::Float(_) | Expr::Bool(_) | Expr::Text(_) => true,
        Expr::Method { on, name, .. } if name == "as_str" => is_still(on, plain),
        Expr::Help { helper: Helper::BoolText | Helper::FloatText, args } => {
            args.iter().all(|arg| is_still(arg, plain))
        }
        _ => false,
    }
}

/// Whether working out a value runs nothing of the program and changes nothing. It may stop.
fn is_still(value: &Expr, plain: &HashSet<String>) -> bool {
    let is_helped = |helper: &Helper| STILL_HELPERS.contains(helper);
    let is_alone = match value {
        // What stands behind some constants is worked out when they are read first.
        Expr::Name(name) => !name.starts_with('*'),
        Expr::Closure { .. } | Expr::Format { .. } | Expr::Deref(_) => false,
        Expr::Help { helper, .. } if is_helped(helper) => true,

        // Two objects may be compared by a method of the program.
        Expr::Binary { left, right, .. } => [left, right].into_iter().any(|one| match &**one {
            Expr::Name(name) => plain.contains(name),
            one => matches!(one, Expr::Int(_) | Expr::Float(_) | Expr::Text(_) | Expr::Bool(_)),
        }),

        Expr::Written(parts) => parts.iter().flatten().all(|text| {
            // A sum may stop, and that is all.
            let text = text.replace("crn::int(", "(").replace(").at(", ")(");
            !text.contains(['<', '>', '|'])
                && !text.contains("==")
                && does(&Expr::Name(text)) <= Does::Looks
        }),
        value => itself(value, When::Early) <= Does::Looks,
    };

    is_alone && value.parts().is_some_and(|parts| parts.into_iter().all(|one| is_still(one, plain)))
}
