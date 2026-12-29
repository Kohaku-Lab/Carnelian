//! `super().__init__(...)`, which gives the fields of the class above their values.
//!
//! There is no object yet that another function could fill, so the lines of the one above stand in the place
//! of the call. Its names are its own: they become `above.name`, which no program can write.

mod apart;
mod line;

pub use line::{above, written_classes};

use crate::check::checker::Checker;
use crate::check::declarations::shaped::above::apart::apart;
use crate::check::declarations::shaped::inherit::is_super;
use crate::check::declarations::shaped::making::INIT;
use crate::diagnostics::Kind;
use crate::source::Span;
use crate::syntax::tree::{Arg, Class, Expr, ExprKind, Function, Name, Param, Stmt, StmtKind};
use crate::types::short;

/// What the names of such lines begin with.
pub const ABOVE: &str = "above.";

/// The lines of an `__init__` with those of the classes above in the place of `super().__init__(...)`,
/// and whether any `super().__init__` call was inlined.
pub fn with_lines_above(
    checker: &mut Checker,
    lines: Vec<Stmt>,
    line: &[&Class],
    depth: usize,
) -> (Vec<Stmt>, bool) {
    let mut made = Vec::new();
    let mut inlined = false;

    for one in lines {
        match called_above(&one) {
            Some(args) => {
                inlined = true;
                made.extend(lines_above(checker, &args, one.span, line, depth));
            }
            None => made.push(one),
        }
    }
    (made, inlined)
}

/// The arguments, if a line is `super().__init__(...)`.
fn called_above(line: &Stmt) -> Option<Vec<Arg>> {
    let StmtKind::Value(Expr { kind: ExprKind::Call { callee, args }, .. }) = &line.kind else {
        return None;
    };
    match &callee.kind {
        ExprKind::Attribute { of, name } if is_super(of) && name.text == INIT => Some(args.clone()),
        _ => None,
    }
}

/// What the nearest class above does with these arguments.
fn lines_above(
    checker: &mut Checker,
    args: &[Arg],
    span: Span,
    line: &[&Class],
    depth: usize,
) -> Vec<Stmt> {
    let Some((class, rest)) = line.split_first() else {
        checker.wrong(Kind::Type, span, "there is no class above this one");
        return Vec::new();
    };

    // Without an `__init__` of its own or above it, a class takes a value for each field.
    let has = |one: &&&Class| one.methods.iter().any(|method| method.name.text == INIT);
    let Some(at) = line.iter().position(|one| has(&one)) else {
        let above = rest.iter().rev().flat_map(|one| &one.fields);
        let fields: Vec<Param> = above.chain(&class.fields).cloned().collect();
        return given(checker, args, &fields, "self.", span);
    };
    let Some(init) = line[at].methods.iter().find(|method| method.name.text == INIT) else {
        return Vec::new();
    };

    let reason =
        checker.blueprints.get(&line[at].name.text).and_then(|bp| bp.blocked.get(INIT)).cloned();
    if let Some(reason) = reason {
        let parent = short(&line[at].name.text);
        let message = format!("cannot call `super().__init__` of `{parent}` because it {reason}");
        checker.wrong(Kind::Type, span, message);
        return Vec::new();
    }

    let prefix = format!("{ABOVE}{depth}.");
    let mut made = given(checker, args, &init.params, &prefix, span);
    let mut init = Function { is_copy: true, ..init.clone() };
    apart(&mut init, &prefix);
    let (inner, _) = with_lines_above(checker, init.body, &line[at + 1..], depth + 1);
    made.extend(inner);
    made
}

/// `before.name = value` for each of these parameters.
fn given(
    checker: &mut Checker,
    args: &[Arg],
    params: &[Param],
    before: &str,
    span: Span,
) -> Vec<Stmt> {
    let mut open: Vec<&Param> = params.iter().collect();
    let mut made = Vec::new();

    for arg in args {
        let at = match &arg.name {
            Some(name) => open.iter().position(|one| one.name.text == name.text),
            None => (!open.is_empty()).then_some(0),
        };
        let Some(at) = at else {
            checker.wrong(Kind::Type, arg.value.span, "the class above takes no such value");
            continue;
        };
        made.push(set(open.remove(at), arg.value.clone(), before));
    }

    for one in open {
        match &one.default {
            Some(default) => made.push(set(one, default.clone(), before)),
            None => {
                let message = format!("the class above needs a value for `{}`", one.name.text);
                checker.wrong(Kind::Type, span, message);
            }
        }
    }
    made
}

/// `before.name = value`.
fn set(param: &Param, value: Expr, before: &str) -> Stmt {
    let span = value.span;
    let text = format!("{before}{}", param.name.text);

    let kind = match before {
        "self." => {
            let me = Box::new(Expr { kind: ExprKind::Name("self".to_owned()), span });
            let name = Name { text: param.name.text.clone(), span };
            let place = Expr { kind: ExprKind::Attribute { of: me, name }, span };
            StmtKind::Put { place, value }
        }
        _ => StmtKind::Assign { name: Name { text, span }, ty: Some(param.ty.clone()), value },
    };
    Stmt { kind, span }
}
