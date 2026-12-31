//! The declarations passed to a body writer and a Python binding.

use std::collections::BTreeSet;
use std::sync::Arc;

use crate::form::declarations::{defaults, imported_errors, module, Errors};
use crate::form::rust::{Expr, Helper, Standard, Stmt, StmtKind};
use crate::program::{self, Function, Mode, Param, Program};
use crate::source::{SourceFile, Span};
use crate::types::{Signature, Type};

/// A file whose declarations have no executable bodies.
fn render(program: &Program) -> crate::form::rust::Module {
    let source = SourceFile::new("team.crn", "");
    module(program, &source, false, |_, _, _, _, _| {}, |_, _, _| Expr::Unit, |p, _| render(p))
}

/// An invalid formatting instruction never reaches the source printer, even in an unused function.
#[test]
fn a_missing_argument_marks_the_call() {
    let file = SourceFile::new("team.crn", "def unused():\n    print()\n");
    let span = Span::new(18, 25);
    let function = crate::types::builtins::Function::PrintWith(false);
    let kind = program::ExprKind::Builtin { function, args: Vec::new() };
    let call = program::Expr { kind, ty: Type::None, span };
    let line = program::Stmt { kind: program::StmtKind::Value(call), span };
    let unused = Function { name: "unused".into(), body: vec![line], ..Function::default() };
    let program = Program { functions: vec![unused], ..Program::default() };

    let module = crate::form::module(&program, &file, false);
    let wrong = module.complete().unwrap_err();
    assert_eq!(wrong.len(), 1);
    assert_eq!(wrong[0].span, span);
    assert!(wrong[0].message.contains("bug in Carnelian"));
}

/// Each standard source gets its own declarations while preserving its errors and locations.
#[test]
fn declared_in_a_standard_module() {
    let function =
        Function { name: "read".into(), raises: vec!["ParseError".into()], ..Function::default() };
    let standard = Program { functions: vec![function], ..Program::default() };
    let source = SourceFile::new("std/sample.crn", "");
    let mut program = Program::default();
    program.library.insert("sample".into(), Arc::new((standard, source)));

    let rust = render(&program);
    let Standard::Defined(file) = &rust.library["sample"] else { panic!("missing library") };
    assert_eq!(file.1.name, "std/sample.crn");
    assert_eq!(file.0.shows, ["ParseError"]);
    assert!(file.0.helpers.contains(&Helper::ParseError));
    assert!(!rust.helpers.contains(&Helper::ParseError));
}

/// A function takes callbacks by reference and returns the shared callback itself.
#[test]
fn borrowed_and_owned_callback_signatures() {
    let signature =
        Signature { takes: Vec::new(), gives: Type::Int, raises: vec![], failure: None };
    let ty = Type::Function(Box::new(signature));
    let one = Param::new("first", ty.clone(), Mode::Read);
    let two = Param::new("second", ty.clone(), Mode::Take);
    let function =
        Function { name: "run".into(), params: vec![one, two], gives: ty, ..Function::default() };
    let program = Program { functions: vec![function], ..Program::default() };

    let rust = render(&program);
    assert_eq!(rust.callbacks[0].1, "std::rc::Rc<dyn Fn() -> i64>");
    assert_eq!(rust.functions[0].params[0].ty, "&Callback1");
    assert_eq!(rust.functions[0].params[1].ty, "&Callback1");
    assert_eq!(rust.functions[0].gives.as_deref(), Some("Callback1"));
}

/// Only closed callback types can leave the scope that supplies their names.
#[test]
fn callback_aliases_keep_their_scope() {
    let closed = |args| super::dependencies::closed(&format!("std::rc::Rc<dyn Fn({args}>"));
    assert!(closed("&str, u64) -> (Option<String>, Vec<u8>)"));
    assert!(closed(") -> i64"));

    for signature in [
        "&str) -> Result<i64, SqlError>",
        "&super::users::UserRef) -> i64",
        "&str) -> Option<T>",
        "&Self) -> bool",
        "&'a str) -> i64",
        "&rusqlite::Row<'_>) -> i64",
        ") -> _",
    ] {
        assert!(!closed(signature), "{signature}");
    }
}

/// Two closures without a printed binding type need no module-level alias.
#[test]
fn immediate_callbacks_are_not_alias_uses() {
    let function = Function { name: "run".into(), ..Function::default() };
    let program = Program { functions: vec![function], ..Program::default() };
    let source = SourceFile::new("team.crn", "");

    let fill = |made: &mut crate::form::rust::Function| {
        for name in ["first", "next"] {
            let value = Expr::Function { params: vec![], gives: Some("i64".into()), body: vec![] };
            let kind = StmtKind::Let {
                name: name.to_owned(),
                mutable: false,
                ty: Some("std::rc::Rc<dyn Fn() -> i64>".into()),
                value: Some(value),
            };
            made.body.push(Stmt { kind, span: Span::default() });
        }
    };

    let rust = module(
        &program,
        &source,
        false,
        |_, _, made, _, _| fill(made),
        |_, _, _| Expr::Unit,
        |p, _| render(p),
    );
    assert!(rust.callbacks.is_empty());
}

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
    let rust = render(&program);

    assert_eq!(rust.functions[0].params[0].ty, "&[String]");
    assert_eq!(rust.functions[0].gives.as_deref(), Some("Result<i64, ReadLogError>"));
    assert_eq!(rust.error_sets[0].name, "ReadLogError");
    assert_eq!(rust.error_sets[0].errors[0].1, "std::io::Error");
    assert_eq!(rust.error_sets[0].errors[1].1, "BadLine");
}

/// Access to data in an owned place uses the `At` trait only where it is needed.
#[test]
fn methods_for_owned_places() {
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
