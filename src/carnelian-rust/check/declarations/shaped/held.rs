//! `with value as name:`, which is a `try` with a `finally`.
//!
//! The value gets the name `with.held`, which no program can write. `__exit__` is called on it behind the
//! lines, however they are left.

use crate::check::declarations::shaped::rewrite::blocks;
use crate::source::Span;
use crate::syntax::tree::{Arg, Expr, ExprKind, Function, Item, Name, Stmt, StmtKind, WithItem};

/// Stands for the call of `__enter__` where nobody takes what it gives.
pub const BEGIN: &str = "with.begin";
/// The same where a name takes it, which asks for that itself unless it is the object.
pub const BEFORE: &str = "with.before";
/// Stands for what the name behind `as` means.
pub const ENTERED: &str = "with.entered";

/// Writes every `with` in these declarations as the lines that it stands for.
pub fn held(items: &mut [Item]) {
    for item in items {
        let methods: Vec<&mut Function> = match item {
            Item::Function(one) => vec![one],
            Item::Class(one) => one.methods.iter_mut().collect(),
            Item::Enum(one) => one.methods.iter_mut().collect(),
            Item::Trait(one) => one.methods.iter_mut().collect(),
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
            blocks(line).into_iter().for_each(without_itself);
        }
    }
}

/// The same for these lines and the blocks below them. `count` says how many there are so far.
fn in_lines(lines: &mut Vec<Stmt>, count: &mut usize) {
    let mut made = Vec::new();
    for mut line in std::mem::take(lines) {
        below(&mut line, count);
        match line.kind {
            StmtKind::With { items, body } => made.extend(opened(&items, body, line.span, count)),
            _ => made.push(line),
        }
    }
    *lines = made;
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
    let special = |name: &str| {
        let callee = Box::new(Expr { kind: ExprKind::Name(name.to_owned()), span: at });
        let args = vec![Arg { name: None, value: held(at) }];
        Expr { kind: ExprKind::Call { callee, args }, span: at }
    };

    // The value, and what the name means.
    let name = Name { text: own.clone(), span: at };
    let value = StmtKind::Assign { name, ty: None, value: first.value.clone() };
    let mut lines = vec![
        Stmt { kind: value, span: at },
        Stmt { kind: StmtKind::Value(special(BEGIN)), span: at },
    ];
    if let Some(name) = &first.name {
        lines[1].kind = StmtKind::Value(special(BEFORE));
        let kind = StmtKind::Assign { name: name.clone(), ty: None, value: special(ENTERED) };
        lines.push(Stmt { kind, span: at });
    }

    // The lines, and what comes after them.
    let exit = Name { text: "__exit__".to_owned(), span: end };
    let exit = ExprKind::Attribute { of: Box::new(held(end)), name: exit };
    let callee = Box::new(Expr { kind: exit, span: end });
    let exit = Expr { kind: ExprKind::Call { callee, args: Vec::new() }, span: end };
    let finally = vec![Stmt { kind: StmtKind::Value(exit), span: at }];

    let body = opened(rest, body, span, count);
    let (handlers, otherwise) = (Vec::new(), Vec::new());
    lines.push(Stmt { kind: StmtKind::Try { body, handlers, otherwise, finally }, span });
    lines
}
