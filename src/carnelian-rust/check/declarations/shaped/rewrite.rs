//! Going through lines to change values in them.

use crate::check::declarations::shaped::inherit::is_super;
use crate::syntax::tree::{Each, Expr, ExprKind, FormatPart, Rescue, Stmt, StmtKind};

/// Calls `change` with every value in these lines and in the blocks below them, the outer ones first.
pub fn rewritten(lines: &mut [Stmt], change: &mut dyn FnMut(&mut Expr)) {
    for line in lines {
        in_line(line, change);
        blocks(line).into_iter().for_each(|block| rewritten(block, change));
    }
}

/// The names of the methods that these lines call by `super()`.
pub fn uses_super(lines: &[Stmt]) -> Vec<String> {
    let mut found = Vec::new();

    for line in lines {
        for value in line.values() {
            value.walk(&mut |one| match &one.kind {
                ExprKind::Attribute { of, name } if is_super(of) => found.push(name.text.clone()),
                _ => {}
            });
        }
        line.blocks().into_iter().for_each(|block| found.extend(uses_super(block)));
        if let StmtKind::Function(one) = &line.kind {
            found.extend(uses_super(&one.body));
        }
    }

    found
}

/// The same for the values right in a line.
fn in_line(line: &mut Stmt, change: &mut dyn FnMut(&mut Expr)) {
    let mut one = |value: &mut Expr| in_value(value, change);

    match &mut line.kind {
        StmtKind::Return(value) => value.iter_mut().for_each(one),
        StmtKind::Raise { error, cause } => {
            one(error);
            cause.iter_mut().for_each(one);
        }
        StmtKind::Assign { value, .. } | StmtKind::Value(value) | StmtKind::Delete(value) => {
            one(value);
        }

        StmtKind::Put { place, value }
        | StmtKind::Update { place, value, .. }
        | StmtKind::Unpack { target: place, rest: _, value } => {
            one(place);
            one(value);
        }
        StmtKind::Assert { condition, message } => {
            one(condition);
            message.iter_mut().for_each(one);
        }

        StmtKind::If { branches, .. } => branches.iter_mut().for_each(|(asked, _)| one(asked)),
        StmtKind::While { condition, .. } => one(condition),
        StmtKind::For { source, .. } => one(source),
        StmtKind::With { items, .. } => items.iter_mut().for_each(|item| one(&mut item.value)),
        StmtKind::Match { subject, arms, .. } => {
            one(subject);
            arms.iter_mut().filter_map(|arm| arm.guard.as_mut()).for_each(one);
        }
        _ => {}
    }
}

/// The blocks below a line, those of a function in it among them.
pub fn blocks(line: &mut Stmt) -> Vec<&mut [Stmt]> {
    match &mut line.kind {
        StmtKind::If { branches, otherwise } => {
            let bodies = branches.iter_mut().map(|(_, body)| body.as_mut_slice());
            bodies.chain([otherwise.as_mut_slice()]).collect()
        }
        StmtKind::While { body, .. } | StmtKind::For { body, .. } => vec![body],
        StmtKind::With { body, .. } => vec![body],
        StmtKind::Match { arms, .. } => {
            arms.iter_mut().map(|arm| arm.body.as_mut_slice()).collect()
        }

        StmtKind::Try { body, handlers, otherwise, finally } => {
            let caught = handlers.iter_mut().map(|one| one.body.as_mut_slice());
            let ends = [otherwise.as_mut_slice(), finally.as_mut_slice()];
            std::iter::once(body.as_mut_slice()).chain(caught).chain(ends).collect()
        }
        StmtKind::Function(one) => vec![&mut one.body],
        _ => vec![],
    }
}

/// The same for a value and those in it.
fn in_value(value: &mut Expr, change: &mut dyn FnMut(&mut Expr)) {
    change(value);
    let mut one = |value: &mut Expr| in_value(value, change);

    match &mut value.kind {
        ExprKind::Bind { name: _, value } => one(value),
        ExprKind::Negate(inner) | ExprKind::Not(inner) => one(inner),
        ExprKind::Attribute { of, .. } | ExprKind::IsNone { of, .. } => one(of),
        ExprKind::Binary { left, right, .. } | ExprKind::Logic { left, right, .. } => {
            one(left);
            one(right);
        }
        ExprKind::Compare { first, rest } => {
            one(first);
            rest.iter_mut().for_each(|(_, value)| one(value));
        }

        ExprKind::Choice { condition, yes, no } => {
            [condition, yes, no].into_iter().for_each(|value| one(value));
        }
        ExprKind::Rescue { value, how } => {
            one(value);
            if let Rescue::Other(error) = how {
                one(error);
            }
        }

        ExprKind::Call { callee, args } => {
            one(callee);
            args.iter_mut().for_each(|arg| one(&mut arg.value));
        }
        ExprKind::Lambda(lambda) => one(&mut lambda.value),
        ExprKind::Index { of, at } => {
            one(of);
            one(at);
        }

        ExprKind::Slice { of, from, to, step } => {
            one(of);
            from.iter_mut().chain(to).chain(step).for_each(|end| one(end));
        }

        _ => in_items(value, change),
    }
}

/// The same for what is made of several values.
fn in_items(value: &mut Expr, change: &mut dyn FnMut(&mut Expr)) {
    let mut one = |value: &mut Expr| in_value(value, change);

    match &mut value.kind {
        ExprKind::List(items) | ExprKind::Tuple(items) | ExprKind::Set(items) => {
            items.iter_mut().for_each(one);
        }

        ExprKind::Expanded { parts, dict: _ } => parts.iter_mut().for_each(|(_, part)| one(part)),
        ExprKind::Dict(entries) => entries.iter_mut().for_each(|(key, value)| {
            one(key);
            one(value);
        }),
        ExprKind::Comprehension(made)
        | ExprKind::Generator(made)
        | ExprKind::SetComprehension(made) => {
            one(&mut made.element);
            in_each(&mut made.each, &mut one);
        }

        ExprKind::DictComprehension(made) => {
            one(&mut made.key);
            one(&mut made.value);
            in_each(&mut made.each, &mut one);
        }

        ExprKind::Format(parts) => parts.iter_mut().for_each(|part| {
            if let FormatPart::Value { value, .. } = part {
                one(value);
            }
        }),
        _ => {}
    }
}

/// The same for what is gone through, and the conditions.
fn in_each(each: &mut Each, one: &mut dyn FnMut(&mut Expr)) {
    one(&mut each.source);
    each.conditions.iter_mut().for_each(&mut *one);
    if let Some(next) = &mut each.next {
        in_each(next, one);
    }
}
