//! Owned request parameters and response records at an asynchronous Rust boundary.

use crate::form::rust::{Expr, Function, Module, Stmt, StmtKind};
use crate::homes::{is_object, Home};
use crate::layout;
use crate::program::{self, Program};
use crate::types::Type;

/// The private entry for each registered function. Its ordinary callable remains unchanged.
pub(super) fn entries(program: &Program, module: &mut Module) {
    if program.handlers.is_empty() {
        return;
    }
    for (i, source) in program.functions.iter().enumerate() {
        if let Some(name) = program.handlers.get(&source.name) {
            let mut entry = module.functions[i].clone();
            entry.name = layout::name(name);
            entry.written.clone_from(name);
            entry.public = false;
            entry.doc = None;
            adapt(&mut entry, source);
            module.functions.push(entry);
        }
    }
}

/// The concrete data held by an extractor or response, never a language handle.
fn data(ty: &Type) -> String {
    let mut bare = ty.clone();
    if let Type::Rust(f) = &mut bare {
        f.stored.clear();
    }
    layout::rust(&bare, Home::Own)
}

/// A record stored in a wrapper as its only tuple field.
fn record(ty: &Type) -> Option<(&str, &Type)> {
    let outer = ty.foreign()?;
    let [one] = outer.args.as_slice() else { return None };
    (outer.stored == [0]).then_some((&outer.path, one))
}

/// The local reference that the handler body sees after the request has reached the worker.
fn input(name: &str, ty: &Type) -> String {
    let mut value = name.to_owned();
    if let Some((path, inner)) = record(ty) {
        let held = layout::stored(inner);
        let outer = layout::type_name(path);
        value = format!("{outer}({held}::from({name}.0))");
    }
    if is_object(ty) {
        value = layout::share(&value);
    }
    format!("let {name} = &{value};")
}

/// The body, including early returns, with the conversions on each side of it.
fn adapt(entry: &mut Function, source: &program::Function) {
    let span = entry.span;
    let mut inputs = Vec::new();
    for (param, taken) in entry.params.iter_mut().zip(&source.params) {
        param.ty = data(&taken.ty);
        if taken.mode == program::Mode::Take {
            continue;
        }
        let kind = StmtKind::Rust(input(&param.name, &taken.ty));
        inputs.push(Stmt { kind, span });
    }

    inputs.append(&mut entry.body);
    let Some(_) = record(&source.gives) else {
        entry.body = inputs;
        return;
    };

    entry.gives = Some(data(&source.gives));
    let value = match inputs.last().map(|s| &s.kind) {
        Some(StmtKind::Last(value) | StmtKind::Return(Some(value))) => {
            let value = value.clone();
            inputs.pop();
            value
        }
        _ => Expr::Unit,
    };

    let work = Expr::block(inputs, value);
    let call = Expr::Written(vec![Ok("async move {".into()), Err(work), Ok("}.await".into())]);
    let response =
        StmtKind::Let { mutable: false, name: "response".into(), ty: None, value: Some(call) };
    let raw = StmtKind::Rust("let record = response.borrow().0.borrow().clone();".into());
    let result = StmtKind::Last(Expr::call("axum::Json", Expr::name("record")));
    entry.body = [response, raw, result].map(|kind| Stmt { kind, span }).into();
}
