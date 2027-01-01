//! `with value as name:`, which is a `try` with a `finally`.
//!
//! The value gets the name `with.held`, which no program can write. It ends behind the lines, however they
//! are left. What the program says for a value that cannot be had is also for one that cannot end.

use crate::source::Span;
use crate::syntax::tree::{
    Arg, Expr, ExprKind, Function, Item, Name, Rescue, Stmt, StmtKind, Target, WithItem,
};
use crate::syntax::write_value;

/// Stands for the call of `__enter__` where nobody takes what it gives.
pub const BEGIN: &str = "with.begin";
/// The same where a name takes it, which asks for that itself unless it is the object.
pub const BEFORE: &str = "with.before";
/// Stands for what the name behind `as` means.
pub const ENTERED: &str = "with.entered";
/// Stands for `open`, which only a `with` can call.
pub const OPEN: &str = "with.open";
/// Stands for a value with an `or raise` or `or stop` behind it.
pub const GIVEN: &str = "with.given";
/// Stands for the end of the value.
pub const LEFT: &str = "with.left";

/// Writes every `with` in these declarations as the lines that it stands for.
pub fn held(items: &mut [Item]) {
    for item in items {
        let methods: Vec<&mut Function> = match item {
            Item::Function(one) => vec![one],
            Item::Class(one) => one.methods.iter_mut().collect(),
            Item::Enum(one) => one.methods.iter_mut().collect(),
            Item::Trait(one) => one.methods.iter_mut().collect(),
            Item::Implement(one) => one.methods.iter_mut().collect(),
            _ => vec![],
        };
        methods.into_iter().for_each(|one| in_lines(&mut one.body, &mut 0));

        match item {
            Item::Class(one) => gives_itself(&one.name, &mut one.methods),
            Item::Enum(one) => gives_itself(&one.name, &mut one.methods),
            _ => {}
        }
    }
}

/// Takes `return self` out of an `__enter__` that gives nothing else. A `with` knows the object by then.
fn gives_itself(of: &Name, methods: &mut [Function]) {
    let is_own = |one: &&mut Function| {
        let gives = one.gives.as_ref().is_some_and(|gives| gives.name.text == of.text);
        one.name.text == "__enter__" && gives && ends_with_itself(&one.body)
    };
    let Some(one) = methods.iter_mut().find(is_own) else {
        return;
    };

    one.gives = None;
    one.gives_itself = true;
    without_itself(&mut one.body);
    if let Some(last) = one.body.last_mut() {
        last.kind = StmtKind::Pass;
    }
}

/// Whether lines end with `return self`, and every other `return` in them is one, too.
fn ends_with_itself(lines: &[Stmt]) -> bool {
    lines.last().is_some_and(is_itself) && !lines.iter().any(gives_other)
}

/// Whether a line, or one below it, gives something else.
fn gives_other(line: &Stmt) -> bool {
    let is_other = matches!(line.kind, StmtKind::Return(_)) && !is_itself(line);
    is_other || line.blocks().into_iter().flatten().any(gives_other)
}

/// Whether a line is `return self`.
fn is_itself(line: &Stmt) -> bool {
    match &line.kind {
        StmtKind::Return(Some(value)) => {
            matches!(&value.kind, ExprKind::Name(name) if name == "self")
        }
        _ => false,
    }
}

/// Makes every `return self` in these lines a `return`.
fn without_itself(lines: &mut [Stmt]) {
    for line in lines {
        if is_itself(line) {
            line.kind = StmtKind::Return(None);
        }
        if !matches!(line.kind, StmtKind::Function(_)) {
            line.blocks_mut().into_iter().for_each(|block| without_itself(block));
        }
    }
}

/// The same for these lines and the blocks below them. `count` says how many there are so far.
fn in_lines(lines: &mut Vec<Stmt>, count: &mut usize) {
    let mut made = Vec::new();
    for mut line in std::mem::take(lines) {
        below(&mut line, count);
        if let StmtKind::If { branches, otherwise } = &mut line.kind {
            made.extend(bindings(branches, otherwise));
        }

        match line.kind {
            StmtKind::With { items, body } => made.extend(opened(&items, body, line.span, count)),
            StmtKind::Chain { targets, value } => {
                let name = saved("chain", value.span, count);
                let kind = Target::Name(name.clone()).assign(value);
                made.push(Stmt { kind, span: line.span });

                for target in targets {
                    made.extend(target.bind_input(named(&name)));
                }
            }
            _ => made.push(line),
        }
    }
    *lines = made;
}

/// A name for the single input to one or several destinations.
fn saved(role: &str, span: Span, count: &mut usize) -> Name {
    *count += 1;
    Name { text: format!("{role}.item{count}"), span }
}

/// A read of the saved input.
fn named(name: &Name) -> Expr {
    Expr { kind: ExprKind::Name(name.text.clone()), span: name.span }
}

/// Puts a condition's assignment just before its test, within the preceding `else` for `elif`.
fn bindings(branches: &mut Vec<(Expr, Vec<Stmt>)>, otherwise: &mut Vec<Stmt>) -> Option<Stmt> {
    for at in (0..branches.len()).rev() {
        let condition = &mut branches[at].0;
        let span = condition.span;
        let Some(assignment) = binding(condition) else { continue };
        if at == 0 {
            return Some(assignment);
        }

        let branches = branches.split_off(at);
        let kind = StmtKind::If { branches, otherwise: std::mem::take(otherwise) };
        *otherwise = vec![assignment, Stmt { kind, span }];
    }
    None
}

/// Replaces the first unconditional binding by its name and gives the assignment that defines it.
pub fn binding(condition: &mut Expr) -> Option<Stmt> {
    let (name, value) = match &mut condition.kind {
        ExprKind::Bind { name, value } => (name.clone(), (**value).clone()),
        ExprKind::Not(one) | ExprKind::Unary(_, one) => return binding(one),
        ExprKind::Compare { first, rest: _ } => return binding(first),
        ExprKind::IsNone { of, is_not: _ } => return binding(of),
        ExprKind::Logic { left, right: _, op: _ } | ExprKind::Binary { left, right: _, op: _ } => {
            return binding(left)
        }
        _ => return None,
    };

    condition.kind = ExprKind::Name(name.text.clone());
    let kind = StmtKind::Assign { name, ty: None, value };
    Some(Stmt { kind, span: condition.span })
}

/// The same for the blocks below a line.
fn below(line: &mut Stmt, count: &mut usize) {
    match &mut line.kind {
        StmtKind::If { branches, otherwise } => {
            branches.iter_mut().for_each(|(_, body)| in_lines(body, count));
            in_lines(otherwise, count);
        }
        StmtKind::While { body, .. } | StmtKind::For { body, .. } | StmtKind::With { body, .. } => {
            in_lines(body, count);
        }
        StmtKind::Match { arms, .. } => {
            arms.iter_mut().for_each(|arm| in_lines(&mut arm.body, count));
        }

        StmtKind::Try { body, handlers, otherwise, finally } => {
            in_lines(body, count);
            handlers.iter_mut().for_each(|one| in_lines(&mut one.body, count));
            in_lines(otherwise, count);
            in_lines(finally, count);
        }
        StmtKind::Function(one) => in_lines(&mut one.body, count),
        _ => {}
    }
}

/// The lines for `with items: body`. Every item but the first stands in the lines of the one before it.
fn opened(items: &[WithItem], body: Vec<Stmt>, span: Span, count: &mut usize) -> Vec<Stmt> {
    let Some((first, rest)) = items.split_first() else {
        return body;
    };
    let at = first.value.span;
    let end = Span::new(span.end, span.end);

    *count += 1;
    let own = match *count {
        1 => "with.held".to_owned(),
        number => format!("with.held{number}"),
    };
    let held = |span: Span| Expr { kind: ExprKind::Name(own.clone()), span };
    let special = |name: &str| called(name, vec![held(at)], at);

    // The value, and what the name means.
    let name = Name { text: own.clone(), span: at };
    let value = StmtKind::Assign { name, ty: None, value: value_of(&first.value) };
    let mut lines = vec![
        Stmt { kind: value, span: at },
        Stmt { kind: StmtKind::Value(special(BEGIN)), span: at },
    ];

    let mut bindings = Vec::new();
    if let Some(target) = &first.target {
        lines[1].kind = StmtKind::Value(special(BEFORE));
        let name = match target {
            Target::Name(n) => n.clone(),
            _ => {
                let name = saved("entered", target.span(), count);
                bindings.extend(target.clone().bind_input(named(&name)));
                name
            }
        };

        let kind = Target::Name(name).assign(special(ENTERED));
        lines.push(Stmt { kind, span: at });
    }

    // The lines, and what comes after them.
    let finally = vec![Stmt { kind: StmtKind::Value(end_of(&first.value, held(end))), span: at }];

    bindings.extend(opened(rest, body, span, count));
    let body = bindings;
    let (handlers, otherwise) = (Vec::new(), Vec::new());
    lines.push(Stmt { kind: StmtKind::Try { body, handlers, otherwise, finally }, span });
    lines
}

/// The value of a `with`, where `open` means that of the language.
fn value_of(value: &Expr) -> Expr {
    let ExprKind::Rescue { value: inner, how } = &value.kind else {
        return with_file(value);
    };
    let given = Box::new(called(GIVEN, vec![with_file(inner)], inner.span));
    Expr { kind: ExprKind::Rescue { value: given, how: how.clone() }, span: value.span }
}

/// The same value, with another name for `open` when it is a call of that.
fn with_file(value: &Expr) -> Expr {
    match &value.kind {
        ExprKind::Call { callee, args } if matches!(&callee.kind, ExprKind::Name(name) if name == "open") =>
        {
            let callee = Expr { kind: ExprKind::Name(OPEN.to_owned()), span: callee.span };
            let kind = ExprKind::Call { callee: Box::new(callee), args: args.clone() };
            Expr { kind, span: value.span }
        }
        _ => value.clone(),
    }
}

/// The end of `held`, which was made from `value`, with what the program says for an error.
fn end_of(value: &Expr, held: Expr) -> Expr {
    let (inner, how): (&Expr, Option<&Rescue>) = match &value.kind {
        ExprKind::Rescue { value, how } => (value, Some(how)),
        _ => (value, None),
    };
    let said = Expr { kind: ExprKind::Text(write_value(inner)), span: inner.span };
    let end = called(LEFT, vec![held, said], inner.span);

    match how {
        Some(how) => {
            let kind = ExprKind::Rescue { value: Box::new(end), how: how.clone() };
            Expr { kind, span: value.span }
        }
        None => end,
    }
}

/// `name(args)`.
fn called(name: &str, args: Vec<Expr>, span: Span) -> Expr {
    let callee = Box::new(Expr { kind: ExprKind::Name(name.to_owned()), span });
    let args = args.into_iter().map(|value| Arg { name: None, value }).collect();
    Expr { kind: ExprKind::Call { callee, args }, span }
}

/// Whether this is what the name behind `as` means.
pub fn is_entered(value: &Expr) -> bool {
    match &value.kind {
        ExprKind::Call { callee, .. } => {
            matches!(&callee.kind, ExprKind::Name(name) if name == ENTERED)
        }
        _ => false,
    }
}
