//! Functions that make a fresh value for each omitted argument.

use std::collections::HashSet;

use crate::check::checker::Checker;
use crate::diagnostics::Kind;
use crate::syntax::tree::{
    Expr, ExprKind, Function, Generic, Item, Name, Param, Rescue, Stmt, StmtKind, TypeForm,
    TypeName,
};
use crate::types::{Numbers, Type};

impl Checker {
    /// Names each computed default in the file that declares it.
    pub(super) fn defaults(&mut self, items: &mut Vec<Item>) {
        let mut names: HashSet<_> = items.iter().map(|one| one.name().text.clone()).collect();
        let mut made = Vec::new();
        let numbers = self.numbers;
        let mut add = |owner: &str, params: &[Param], open: &[Generic]| {
            for param in params {
                let Some(value) = &param.default else { continue };
                let direct = simple(value, &param.ty, numbers);
                if direct || self.defaults.contains_key(&value.span.start) {
                    continue;
                }
                self.check_default(value, params);
                if self.is_said(value.span) {
                    continue;
                }

                let mut text = named(owner, &param.name.text);
                while self.taken.contains_key(&text) || !names.insert(text.clone()) {
                    text.push('_');
                }

                self.defaults.insert(value.span.start, text.clone());
                let name = Name { text, span: value.span };
                made.push(Item::Function(factory(name, param, value, open)));
            }
        };

        for item in &*items {
            let owner = &item.name().text;
            let mut open: &[Generic] = &[];
            let methods = match item {
                Item::Function(one) => {
                    add(owner, &one.params, &one.generics);
                    continue;
                }
                Item::Class(one) => {
                    open = &one.generics;
                    add(owner, &one.fields, open);
                    &one.methods
                }

                Item::Enum(one) => {
                    for part in &one.variants {
                        add(&format!("{owner}_{}", part.name.text), &part.parts, &[]);
                    }
                    &one.methods
                }
                Item::Trait(one) => &one.methods,
                Item::Implement(one) => &one.methods,
                _ => continue,
            };

            for method in methods {
                let types = [open, &method.generics].concat();
                add(&format!("{owner}_{}", method.name.text), &method.params, &types);
            }
        }
        items.extend(made);
    }

    /// The initializer to put into a constructor, before its own arguments come into scope.
    pub fn field_default(&self, value: &Expr) -> Expr {
        let Some(function) = self.defaults.get(&value.span.start) else { return value.clone() };
        let span = value.span;
        let callee = Box::new(Expr { kind: ExprKind::Name(function.clone()), span });
        Expr { kind: ExprKind::Call { callee, args: Vec::new() }, span }
    }

    /// A default has no receiver, other arguments or caller to raise an error to.
    fn check_default(&mut self, value: &Expr, params: &[Param]) {
        value.walk(&mut |one| {
            let message = match &one.kind {
                ExprKind::Name(name)
                    if name == "self" || params.iter().any(|p| p.name.text == *name) =>
                {
                    format!("a default cannot use `{name}`")
                }
                ExprKind::Rescue { how: Rescue::Pass | Rescue::Other(_), .. } => {
                    "a default cannot raise; use `or stop`".to_owned()
                }
                _ => return,
            };

            self.wrong(Kind::Type, one.span, message);
        });
    }
}

/// What the function for the default of `param` is called, as Rust names a function.
fn named(owner: &str, param: &str) -> String {
    let text = format!("{owner}_default_{param}").to_lowercase();
    let start = text.len() - text.trim_start_matches('_').len();
    let words = text[start..].split('_').filter(|word| !word.is_empty());
    format!("{}{}", &text[..start], words.collect::<Vec<_>>().join("_"))
}

/// Only scalar literals of that very type and empty outer containers need no steps to build their contents.
fn simple(value: &Expr, ty: &TypeName, numbers: Numbers) -> bool {
    // No type with brackets takes a scalar, which is said where the field is read.
    let is_scalar = match ty.form {
        TypeForm::LeftOut => true,
        TypeForm::Named => {
            let scalar = numbers.named(&ty.name.text);
            !ty.args.is_empty() || scalar.is_some_and(|ty| !matches!(ty, Type::Sized(_)))
        }
        _ => false,
    };

    match &value.kind {
        ExprKind::None => true,
        ExprKind::Int(_)
        | ExprKind::Float(_)
        | ExprKind::Text(_)
        | ExprKind::Bytes(_)
        | ExprKind::Bool(_) => is_scalar,
        ExprKind::Unary(_, one) => {
            is_scalar && matches!(one.kind, ExprKind::Int(_) | ExprKind::Float(_))
        }

        _ if ty.or_none => false,
        ExprKind::List(items) | ExprKind::Set(items) => items.is_empty(),
        ExprKind::Dict(entries) => entries.is_empty(),
        ExprKind::Call { .. } => written(value),
        _ => false,
    }
}

/// A literal, a named value or a collection of them needs no function.
fn written(value: &Expr) -> bool {
    match &value.kind {
        ExprKind::Int(_)
        | ExprKind::Float(_)
        | ExprKind::Text(_)
        | ExprKind::Bytes(_)
        | ExprKind::Bool(_)
        | ExprKind::None
        | ExprKind::Name(_) => true,
        ExprKind::Attribute { of, .. } => matches!(of.kind, ExprKind::Name(_)),

        ExprKind::List(_)
        | ExprKind::Set(_)
        | ExprKind::Tuple(_)
        | ExprKind::Dict(_)
        | ExprKind::Unary(..) => value.children().into_iter().all(written),
        ExprKind::Call { callee, args } => {
            matches!(&callee.kind, ExprKind::Name(name) if name == "set") && args.is_empty()
        }
        _ => false,
    }
}

/// Whether this type uses a type parameter of the enclosing declaration.
fn uses(ty: &TypeName, name: &str) -> bool {
    ty.name.text == name || ty.args.iter().any(|arg| uses(arg, name))
}

/// A zero-argument function whose return expression belongs to the declaration.
fn factory(name: Name, param: &Param, value: &Expr, open: &[Generic]) -> Function {
    let kind = StmtKind::Return(Some(value.clone()));
    let generics = open.iter().filter(|g| uses(&param.ty, &g.name.text)).cloned().collect();

    Function {
        name,
        body: vec![Stmt { kind, span: value.span }],
        gives: Some(TypeName { is_view: false, ..param.ty.clone() }),
        says_none: false,
        params: Vec::new(),
        generics,
        raises: Vec::new(),
        decorators: Vec::new(),
        method_kind: Default::default(),
        receiver: None,

        end: value.span,
        doc: None,
        exported: None,
        releases: None,
        contract: None,
        above_of: None,
        gives_itself: false,
        is_copy: false,
        is_added: false,
        is_async: false,
    }
}
