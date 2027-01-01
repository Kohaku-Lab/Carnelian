//! Representations, including the difference between `bytes` and a list of `u8`.

use crate::form::rust::{Expr, Helper, Sign, Stmt, StmtKind};
use crate::form::words::shown::{reference, Words};
use crate::program::{Comparison, Program};
use crate::types::Type;

impl Words<'_> {
    /// The same for an error, which may say it itself, as may one in its place.
    fn of_error(&self, name: &str, value: Expr) -> Expr {
        value.method(repr_of_error(self.program, name), vec![])
    }

    /// The text of `repr`, where strings are quoted even at the top level.
    pub fn repr(&mut self, ty: &Type, value: Expr) -> Expr {
        let ty = ty.held();
        match ty {
            Type::Rust(_) => return value.method("to_string", vec![]),
            Type::Class(id, _) if id.is_error => return self.of_error(&id.path, value),
            _ => {}
        }
        self.describe(ty);
        let value = reference(ty, value);
        if !contains_bytes(ty) {
            return self.help(Helper::Repr, vec![value]);
        }

        if *ty == Type::Bytes {
            return self.help(Helper::Repr, vec![Expr::call("crn::Bytes", value).borrow()]);
        }
        let mut body = vec![binding("__value", value, false)];
        body.push(binding("__out", Expr::Text(String::new()).to_text(), true));
        write(&mut body, ty, Expr::name("__value"), false, self.program.needs.goes_round);
        Expr::block(body, Expr::name("__out"))
    }

    /// A field needs an adapter only where Rust's type has lost the bytes distinction.
    pub fn field_repr(&mut self, ty: &Type, value: Expr) -> Option<Expr> {
        if !contains_bytes(ty) {
            return None;
        }
        if *ty == Type::Bytes {
            self.need(Helper::ReprBytes);
            return Some(Expr::call("crn::Bytes", value));
        }

        self.need(Helper::ReprWritten);
        let value = inside(ty, value);
        Some(Expr::call("crn::Written", self.repr(ty, value)))
    }
}

/// The method of an error that gives its `repr`.
pub fn repr_of_error(program: &Program, name: &str) -> &'static str {
    let mut all = program.classes.iter().chain(&program.others);
    let class = all.find(|one| one.name.path == name);
    let says = class.map(|one| one.says).unwrap_or_default();

    let is_asked = program.needs.says_errors;
    match (says.repr, is_asked && program.open_errors.contains(name), is_asked && says.named) {
        (true, ..) => "repr",
        (_, true, _) => "__repr",
        (_, _, true) => "__named",
        _ => "to_string",
    }
}

/// Only the immediate structural types share the representation of their elements.
pub fn contains_bytes(ty: &Type) -> bool {
    match ty {
        Type::Bytes => true,
        Type::List(t) | Type::Set(t) | Type::Maybe(t) | Type::Own(t) => contains_bytes(t),
        Type::Dict(k, v) => contains_bytes(k) || contains_bytes(v),
        Type::Tuple(parts) => parts.iter().any(contains_bytes),
        _ => false,
    }
}

/// A container stored inside another value is a pointer unless that place says `own`.
fn inside(ty: &Type, value: Expr) -> Expr {
    match ty {
        Type::List(_) | Type::Set(_) | Type::Dict(..) => {
            value.method("borrow", vec![]).deref().borrow()
        }
        _ => value,
    }
}

/// A statement in a representation of an already evaluated value.
fn statement(kind: StmtKind) -> Stmt {
    Stmt { kind, span: Default::default() }
}

/// A name within the block writing one representation.
fn binding(name: &str, value: Expr, mutable: bool) -> Stmt {
    statement(StmtKind::Let { name: name.into(), mutable, ty: None, value: Some(value) })
}

/// Adds punctuation to the one output buffer.
fn push(text: &str) -> Stmt {
    let push = Expr::name("__out").method("push_str", vec![Expr::Text(text.into())]);
    statement(StmtKind::Value(push))
}

/// Writes structural values with byte leaves to the same buffer, without copying their containers.
fn write(out: &mut Vec<Stmt>, ty: &Type, value: Expr, nested: bool, round: bool) {
    if !contains_bytes(ty) {
        return leaf(out, value);
    }

    let value = if nested { inside(ty, value) } else { value };
    match ty.held() {
        Type::List(item) => sequence(out, value, None, item, false, round),
        Type::Set(item) => sequence(out, value, None, item, true, round),
        Type::Dict(key, item) => sequence(out, value, Some(key), item, false, round),

        Type::Maybe(item) => {
            let condition = Expr::IsSome { name: "__some".into(), value: Box::new(value) };
            let mut body = Vec::new();
            write(&mut body, item, Expr::name("__some"), true, round);
            let otherwise = vec![push("None")];
            out.push(statement(StmtKind::If { condition, body, otherwise }));
        }

        Type::Tuple(parts) => {
            out.push(push("("));
            for (at, part) in parts.iter().enumerate() {
                if at > 0 {
                    out.push(push(", "));
                }
                let field = Expr::Field { of: Box::new(value.clone()), name: at.to_string() };
                write(out, part, field.borrow(), true, round);
            }
            out.push(push(if parts.len() == 1 { ",)" } else { ")" }));
        }

        Type::Bytes => leaf(out, Expr::call("crn::Bytes", value).borrow()),
        _ => leaf(out, value),
    }
}

/// A value that has its own representation.
fn leaf(out: &mut Vec<Stmt>, value: Expr) {
    let args = vec![value, Expr::BorrowMut(Box::new(Expr::name("__out")))];
    let call = Expr::Call { function: "crn::Repr::write".into(), args };
    out.push(statement(StmtKind::Value(call)));
}

/// Lists, sets and dictionaries in iteration order.
fn sequence(
    out: &mut Vec<Stmt>,
    value: Expr,
    key: Option<&Type>,
    item: &Type,
    set: bool,
    round: bool,
) {
    let condition =
        Expr::binary(Expr::name("__at"), Sign::Comparison(Comparison::Differs), Expr::Int(0));
    let comma = StmtKind::If { condition, body: vec![push(", ")], otherwise: vec![] };
    let mut body = vec![statement(comma)];

    let pattern = match key {
        Some(key) => {
            write(&mut body, key, Expr::name("__key"), true, round);
            body.push(push(": "));
            "(__at, (__key, __item))"
        }
        None => "(__at, __item)",
    };

    write(&mut body, item, Expr::name("__item"), true, round);
    let source = value.clone().method("iter", vec![]).method("enumerate", vec![]);
    let parts = statement(StmtKind::For {
        label: None,
        pattern: pattern.into(),
        source,
        is_slice: false,
        is_iterator: true,
        body,
    });
    let (left, right) = if set || key.is_some() { ("{", "}") } else { ("[", "]") };
    let parts = vec![push(left), parts, push(right)];

    if set {
        let condition = value.method("is_empty", vec![]);

        out.push(statement(StmtKind::If {
            condition,
            body: vec![push("set()")],
            otherwise: parts,
        }));
    } else if round {
        let again = if key.is_some() { "{...}" } else { "[...]" };
        out.push(once(value, again, parts));
    } else {
        out.extend(parts);
    }
}

/// The same guard as the ordinary representation, around the byte-aware writer.
fn once(value: Expr, again: &str, body: Vec<Stmt>) -> Stmt {
    let place = Expr::call("std::ptr::from_ref", value).method("cast", vec![]);
    let out = Expr::BorrowMut(Box::new(Expr::name("__out")));
    let block = Expr::block(body, Expr::Unit);
    let write = Expr::Closure { params: vec!["mut __out".into()], value: Box::new(block) };
    let args = vec![place, Expr::Text(again.into()), out, write];
    statement(StmtKind::Value(Expr::Call {
        function: "carnelian_std::Once::write_at".into(),
        args,
    }))
}
