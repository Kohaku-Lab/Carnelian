//! `__init__`, which makes an object.
//!
//! There is no object before every field has a value. So a field is a variable of its own in these lines, by
//! the name `self.field`, which no program can write as one. What is known about variables says whether
//! each of them has a value at the end, where the object is made of them.

use crate::check::checker::Checker;
use crate::check::declarations::shaped::rewrite::rewritten;
use crate::check::flow::given_everywhere;
use crate::check::values::given_in;
use crate::diagnostics::{Diagnostic, Kind};
use crate::source::Span;
use crate::syntax::tree::{
    Arg, Class, Expr, ExprKind, Function, Item, MethodKind, Name, Param, Stmt, StmtKind, TypeName,
};

/// The name of the method that makes an object.
pub const INIT: &str = "__init__";

/// What stands for a new object with these fields, where a function is called.
pub const NEW: &str = "self.new";

/// Turns the `__init__` of every class into a function that gives an object.
pub fn makers(checker: &mut Checker, items: &mut [Item]) {
    for item in items {
        let Item::Class(class) = item else {
            continue;
        };
        let Some(at) = class.methods.iter().position(|method| {
            method.name.text == INIT && method.method_kind == MethodKind::Instance
        }) else {
            continue;
        };

        let method = class.methods.remove(at);
        class.maker = Some(Box::new(maker(checker, class, method)));
    }
}

/// The function that makes an object of a class.
fn maker(checker: &mut Checker, class: &Class, mut method: Function) -> Function {
    let mut wrong: Vec<Diagnostic> = Vec::new();
    let is_field = |name: &str| class.fields.iter().any(|field| field.name.text == name);

    unknown_fields(&mut method.body, class, &mut wrong);
    let (mut tail, use_of_self) = after_fields(&mut method.body, is_field);
    rewritten(&mut method.body, &mut |one| {
        let Some(name) = of_self(one) else {
            if matches!(&one.kind, ExprKind::Name(name) if name == "self") {
                wrong.push(not_whole(one.span));
            }
            return;
        };

        match is_field(&name) {
            true => one.kind = ExprKind::Name(format!("self.{name}")),
            false => {
                wrong.push(not_whole(one.span));
                one.kind = ExprKind::None;
            }
        }
    });
    given(&mut method.body, &class.fields, &mut wrong);

    given(&mut tail, &class.fields, &mut wrong);
    if !method.is_copy {
        checker.found.append(&mut wrong);
    }

    with_defaults(checker, &mut method, &class.fields);
    let span = tail.first().map_or(method.name.span, |line| line.span);
    let args = class.fields.iter().map(|field| {
        let kind = ExprKind::Name(format!("self.{}", field.name.text));
        Arg { name: Some(field.name.clone()), value: Expr { kind, span } }
    });
    let callee = Box::new(Expr { kind: ExprKind::Name(format!("{NEW}{use_of_self}")), span });
    let made = Expr { kind: ExprKind::Call { callee, args: args.collect() }, span };

    let value = if tail.is_empty() { made } else { finish(&mut method.body, tail, made) };
    method.body.push(Stmt { kind: StmtKind::Return(Some(value)), span });
    method
}

/// Separates the lines that need the complete object and identifies the first use.
fn after_fields(body: &mut Vec<Stmt>, is_field: impl Fn(&str) -> bool) -> (Vec<Stmt>, String) {
    for (at, line) in body.iter().enumerate() {
        let mut first = None;
        rewritten(&mut [line.clone()], &mut |one| {
            if of_self(one).is_some_and(|name| is_field(&name)) {
                one.kind = ExprKind::None;
            }
            if let ExprKind::Call { callee, .. } = &one.kind {
                if let Some(name) = of_self(callee).filter(|name| !is_field(name)) {
                    first.get_or_insert(name);
                }
            }

            if matches!(&one.kind, ExprKind::Name(name) if name == "self") {
                first.get_or_insert_with(|| "self".to_owned());
            }
        });
        if let Some(name) = first {
            return (body.split_off(at), name);
        }
        if leaves(line) {
            return (body.split_off(at), "return".to_owned());
        }
    }
    (Vec::new(), String::new())
}

/// Whether this line or one below it returns from the constructor.
fn leaves(line: &Stmt) -> bool {
    matches!(line.kind, StmtKind::Return(_)) || line.blocks().into_iter().flatten().any(leaves)
}

/// Binds the complete object and calls its methods before returning it.
fn finish(body: &mut Vec<Stmt>, tail: Vec<Stmt>, made: Expr) -> Expr {
    let span = made.span;
    let name = Name { text: "self".to_owned(), span };
    let kind = StmtKind::Assign { name: name.clone(), ty: None, value: made };
    body.push(Stmt { kind, span });

    body.extend(tail);
    Expr { kind: ExprKind::Name(name.text), span }
}

/// The field or the method that `self.name` reaches.
fn of_self(one: &Expr) -> Option<String> {
    match &one.kind {
        ExprKind::Attribute { of, name } => {
            matches!(&of.kind, ExprKind::Name(of) if of == "self").then(|| name.text.clone())
        }
        _ => None,
    }
}

/// Finds the lines that give something a value which is no field. They stand for nothing from here on.
fn unknown_fields(lines: &mut [Stmt], class: &Class, wrong: &mut Vec<Diagnostic>) {
    for line in lines {
        if let StmtKind::Put { place, .. } = &line.kind {
            let name = of_self(place);
            let is_field = |name: &str| class.fields.iter().any(|field| field.name.text == name);
            if let Some(name) = name.filter(|name| !is_field(name)) {
                let message = format!("`{}` has no field `{name}`", class.name.text);
                let one = Diagnostic::new(Kind::Name, place.span, message);
                wrong.push(one.or("say it above, with its type", format!("{name}: int")));
                line.kind = StmtKind::Pass;
            }
        }
    }
}

/// What is wrong when the object itself is used.
fn not_whole(span: Span) -> Diagnostic {
    let message = "there is no object yet: `__init__` only gives every field its value";
    let wrong = Diagnostic::new(Kind::Type, span, message);
    wrong.or("do this in a function that makes one", "def made(...):")
}

/// The type of a field, without `own`, for the name that has its value before there is an object.
fn local_type(field: &Param) -> TypeName {
    TypeName { is_own: false, ..field.ty.clone() }
}

/// Lets each line that gives a field its value say the type of that field, and finds what ends too soon.
fn given(lines: &mut [Stmt], fields: &[Param], wrong: &mut Vec<Diagnostic>) {
    for line in lines {
        match &mut line.kind {
            StmtKind::Put { place: Expr { kind: ExprKind::Name(name), span }, value } => {
                let field = fields.iter().find(|field| name[5..] == field.name.text);
                let ty = field.map(local_type);
                let name = Name { text: name.clone(), span: *span };
                line.kind = StmtKind::Assign { name, ty, value: value.clone() };
            }

            StmtKind::Return(value) => {
                if value.is_some() {
                    let message = "`__init__` cannot return another value";
                    wrong.push(Diagnostic::new(Kind::Type, line.span, message));
                }
                *value = Some(Expr { kind: ExprKind::Name("self".to_owned()), span: line.span });
            }

            StmtKind::If { branches, otherwise } => {
                branches.iter_mut().for_each(|(_, body)| given(body, fields, wrong));
                given(otherwise, fields, wrong);
            }
            StmtKind::While { body, .. } | StmtKind::For { body, .. } => given(body, fields, wrong),
            StmtKind::With { body, .. } => given(body, fields, wrong),
            StmtKind::Match { arms, .. } => {
                arms.iter_mut().for_each(|arm| given(&mut arm.body, fields, wrong));
            }

            StmtKind::Try { body, handlers, otherwise, finally } => {
                given(body, fields, wrong);
                handlers.iter_mut().for_each(|one| given(&mut one.body, fields, wrong));
                given(otherwise, fields, wrong);
                given(finally, fields, wrong);
            }
            _ => {}
        }
    }
}

/// Lets a field with a default begin with that, unless the lines give it a value on every way.
fn with_defaults(checker: &Checker, method: &mut Function, fields: &[Param]) {
    let bound = || {
        let params = method.params.iter().map(|param| param.name.text.clone());
        params.chain(given_in(&method.body)).collect()
    };
    let given = given_everywhere(&[&method.body], &|one| checker.exits_behind(one, bound));
    let is_open =
        |field: &&Param| !given.contains_key(format!("self.{}", field.name.text).as_str());

    let first = fields.iter().filter(is_open).filter_map(|field| {
        let name = Name { text: format!("self.{}", field.name.text), ..field.name.clone() };
        let ty = Some(local_type(field));
        let value = checker.field_default(field.default.as_ref()?);
        Some(Stmt { kind: StmtKind::Assign { name, ty, value }, span: method.name.span })
    });
    let first: Vec<Stmt> = first.collect();
    method.body.splice(0..0, first);
}
