//! Iterative `Drop`, `Clone`, and `PartialEq` for self-recursive structs (`Option<Box<Self>>`).

use crate::backend::rust::text::Rust;
use crate::lower::forms::{Field, Struct};

/// Writes iterative `Drop`, `Clone`, and (when structural equality applies) `PartialEq`.
pub fn impls(out: &mut Rust, one: &Struct) {
    if one.self_boxed.is_empty() {
        return;
    }

    write_drop(out, one);
    write_clone(out, one);
    if one.auto_eq {
        write_partial_eq(out, one);
    }
}

/// Writes an iterative `Drop` so deep recursive chains never overflow the call stack.
fn write_drop(out: &mut Rust, one: &Struct) {
    let origin = Some(one.span);
    let (holds, args) = (&one.abilities.holds, &one.abilities.args);
    out.line(0, &format!("\nimpl{holds} Drop for {}{args} {{", one.name), origin);
    out.line(1, "fn drop(&mut self) {", origin);

    if let [field] = one.self_boxed.as_slice() {
        out.line(2, &format!("let mut next = self.{field}.take();"), origin);
        out.line(2, "while let Some(mut node) = next {", origin);
        out.line(3, &format!("next = node.{field}.take();"), origin);
        out.line(2, "}", origin);
    } else {
        write_tree_drop(out, one);
    }

    out.line(1, "}", origin);
    out.line(0, "}", origin);
}

/// Writes an iterative worklist `Drop` for structs with multiple `Option<Box<Self>>` fields.
fn write_tree_drop(out: &mut Rust, one: &Struct) {
    let origin = Some(one.span);
    out.line(2, "let mut stack = Vec::new();", origin);
    for field in &one.self_boxed {
        out.line(
            2,
            &format!("if let Some(one) = self.{field}.take() {{ stack.push(one); }}"),
            origin,
        );
    }

    out.line(2, "while let Some(mut node) = stack.pop() {", origin);
    for field in &one.self_boxed {
        out.line(
            3,
            &format!("if let Some(one) = node.{field}.take() {{ stack.push(one); }}"),
            origin,
        );
    }
    out.line(2, "}", origin);
}

/// Writes an iterative `Clone` (tail-pointer loop for chains, post-order stack for trees).
fn write_clone(out: &mut Rust, one: &Struct) {
    let origin = Some(one.span);
    let (generics, args) = (&one.abilities.generics, &one.abilities.args);
    out.line(0, &format!("\nimpl{generics} Clone for {}{args} {{", one.name), origin);
    out.line(1, "fn clone(&self) -> Self {", origin);

    if let [field] = one.self_boxed.as_slice() {
        let head = copy_fields(&one.fields, "self", &[field]);
        let step = copy_fields(&one.fields, "node", &[field]);
        out.line(2, &format!("let mut head = Self {{ {head} }};"), origin);
        out.line(2, "let mut tail = &mut head;", origin);
        out.line(2, &format!("let mut cur = self.{field}.as_deref();"), origin);

        out.line(2, "while let Some(node) = cur {", origin);
        out.line(3, &format!("tail.{field} = Some(Box::new(Self {{ {step} }}));"), origin);
        out.line(3, &format!("tail = tail.{field}.as_deref_mut().unwrap();"), origin);
        out.line(3, &format!("cur = node.{field}.as_deref();"), origin);
        out.line(2, "}", origin);
        out.line(2, "head", origin);
    } else {
        write_tree_clone(out, one);
    }

    out.line(1, "}", origin);
    out.line(0, "}", origin);
}

/// Writes a zero-unsafe post-order iterative `Clone` for structs with multiple `Option<Box<Self>>` fields.
fn write_tree_clone(out: &mut Rust, one: &Struct) {
    let origin = Some(one.span);
    out.line(2, "let mut work = vec![(self, false)];", origin);
    out.line(2, "let mut built: Vec<Self> = Vec::new();", origin);
    out.line(2, "while let Some((node, ready)) = work.pop() {", origin);
    out.line(3, "if ready {", origin);

    for field in &one.self_boxed {
        let pop =
            format!("let {field} = node.{field}.as_ref().map(|_| Box::new(built.pop().unwrap()));");
        out.line(4, &pop, origin);
    }

    let inits: Vec<String> = one
        .fields
        .iter()
        .map(|f| match one.self_boxed.contains(&f.name) {
            true => f.name.clone(),
            false => format!("{}: {}", f.name, clone_expr(f, "node")),
        })
        .collect();

    out.line(4, &format!("built.push(Self {{ {} }});", inits.join(", ")), origin);
    out.line(3, "} else {", origin);
    out.line(4, "work.push((node, true));", origin);
    for field in &one.self_boxed {
        let push =
            format!("if let Some(one) = node.{field}.as_deref() {{ work.push((one, false)); }}");
        out.line(4, &push, origin);
    }

    out.line(3, "}", origin);
    out.line(2, "}", origin);
    out.line(2, "built.pop().unwrap()", origin);
}

/// Writes an iterative `PartialEq` so deep equality checks never overflow the stack.
fn write_partial_eq(out: &mut Rust, one: &Struct) {
    let origin = Some(one.span);
    let generics = one.abilities.generics.replace(": Clone", ": PartialEq");
    let args = &one.abilities.args;
    out.line(0, &format!("\nimpl{generics} PartialEq for {}{args} {{", one.name), origin);
    out.line(1, "fn eq(&self, other: &Self) -> bool {", origin);

    let plain_checks: Vec<String> = one
        .fields
        .iter()
        .filter(|field| !one.self_boxed.contains(&field.name))
        .map(|field| format!("x.{} != y.{}", field.name, field.name))
        .collect();

    if let [field] = one.self_boxed.as_slice() {
        out.line(2, "let (mut a, mut b) = (Some(self), Some(other));", origin);
        out.line(2, "while let (Some(x), Some(y)) = (a, b) {", origin);
        if !plain_checks.is_empty() {
            out.line(3, &format!("if {} {{ return false; }}", plain_checks.join(" || ")), origin);
        }

        out.line(3, &format!("a = x.{field}.as_deref();"), origin);
        out.line(3, &format!("b = y.{field}.as_deref();"), origin);
        out.line(2, "}", origin);
        out.line(2, "a.is_none() && b.is_none()", origin);
    } else {
        write_tree_eq(out, one, &plain_checks);
    }

    out.line(1, "}", origin);
    out.line(0, "}", origin);
}

/// Writes an iterative stack-based `PartialEq` body for multi-field recursive structs.
fn write_tree_eq(out: &mut Rust, one: &Struct, plain_checks: &[String]) {
    let origin = Some(one.span);
    out.line(2, "let mut stack = vec![(self, other)];", origin);
    out.line(2, "while let Some((x, y)) = stack.pop() {", origin);
    if !plain_checks.is_empty() {
        out.line(3, &format!("if {} {{ return false; }}", plain_checks.join(" || ")), origin);
    }

    for field in &one.self_boxed {
        out.line(3, &format!("match (x.{field}.as_deref(), y.{field}.as_deref()) {{"), origin);
        out.line(4, "(Some(l), Some(r)) => stack.push((l, r)),", origin);
        out.line(4, "(None, None) => {}", origin);
        out.line(4, "_ => return false,", origin);
        out.line(3, "}", origin);
    }

    out.line(2, "}", origin);
    out.line(2, "true", origin);
}

/// Struct field initializers copying non-recursive fields from `src` and setting `skipped` to `None`.
fn copy_fields(fields: &[Field], src: &str, skipped: &[&String]) -> String {
    let parts: Vec<String> = fields
        .iter()
        .map(|field| match skipped.iter().any(|one| **one == field.name) {
            true => format!("{}: None", field.name),
            false => format!("{}: {}", field.name, clone_expr(field, src)),
        })
        .collect();
    parts.join(", ")
}

/// Value expression for copying one field from `src`, avoiding `.clone()` on `Copy` fields.
fn clone_expr(field: &Field, src: &str) -> String {
    match field.is_plain {
        true => format!("{src}.{}", field.name),
        false => format!("{src}.{}.clone()", field.name),
    }
}
