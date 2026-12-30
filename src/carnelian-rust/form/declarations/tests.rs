//! The declarations passed to a body writer and a Python binding.

use std::collections::BTreeSet;

use crate::form::declarations::{defaults, imported_errors, module, Errors};
use crate::form::rust::Expr;
use crate::program::{self, Function, Mode, Param, Program};
use crate::source::Span;
use crate::types::Type;

/// Several errors have a single return type and an alternative for each cause.
#[test]
fn function_heads_and_errors() {
    let mut list = Param::new("items", Type::List(Box::new(Type::Str)), Mode::Read);
    list.is_view = true;
    let function = Function {
        name: "read_log".into(),
        params: vec![list],
        raises: vec!["IoError".into(), "BadLine".into()],
        gives: Type::Int,
        ..Function::default()
    };
    let program = Program { functions: vec![function], ..Program::default() };
    let rust = module(&program, "test.crn", |_, _, _, _| {}, |_, _, _| Expr::Unit);

    assert_eq!(rust.functions[0].params[0].ty, "&[String]");
    assert_eq!(rust.functions[0].gives.as_deref(), Some("Result<i64, ReadLogError>"));
    assert_eq!(rust.error_sets[0].name, "ReadLogError");
    assert_eq!(rust.error_sets[0].errors[0].1, "std::io::Error");
    assert_eq!(rust.error_sets[0].errors[1].1, "BadLine");
}

/// Access to data in an owned place uses the `At` trait only where it is needed.
#[test]
fn methods_for_owned_places() {
    let render =
        |program: &Program| module(program, "team.crn", |_, _, _, _| {}, |_, _, _| Expr::Unit);
    let mut program = Program::default();
    assert!(render(&program).uses.is_empty());
    program.needs.owns_objects = true;
    assert_eq!(render(&program).uses, ["carnelian_std::own::At"]);
}

/// Importing a set qualifies the errors but leaves the defining module's case names alone.
#[test]
fn same_short_error_name_in_two_modules() {
    let function = Function {
        name: "read".into(),
        raises: vec!["super::a::Bad".into(), "super::b::Bad".into()],
        ..Function::default()
    };
    let program = Program { functions: vec![function], ..Program::default() };
    let mut errors = Errors::new(&program);
    let raised = imported_errors("super::shop", errors.entries).collect();
    errors.entries = raised;
    assert_eq!(errors.lookup("super::shop::read"), Some("super::shop::ReadError"));
    assert_eq!(errors.cases("super::shop::read")[0].1, "Bad");
    assert_eq!(errors.cases("super::shop::read")[1].1, "Bad_");
}

/// An exported parameter's default can be reused without the outer passing convention.
#[test]
fn default_by_source_site() {
    let mut count = Param::new("count", Type::Int, Mode::Read);
    let value =
        program::Expr { kind: program::ExprKind::Int(4), ty: Type::Int, span: Span::new(20, 21) };
    count.default = Some(program::Default { value, written: "4".into() });
    let function = Function { is_python: true, params: vec![count], ..Function::default() };
    let program = Program { functions: vec![function], ..Program::default() };

    let values = defaults(&program, &mut BTreeSet::new(), |value, _, _| match value.kind {
        program::ExprKind::Int(n) => Expr::Int(n),
        _ => Expr::Unit,
    });
    assert!(matches!(values.get(&20), Some(Expr::Int(4))));
}
