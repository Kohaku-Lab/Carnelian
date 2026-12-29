//! Classes.

use std::collections::HashSet;

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Field, Function, Struct};
use crate::lower::names::{name, type_name};
use crate::lower::types::owned;
use crate::program::{self, is_public, VarId};
use crate::types::short;

impl Lowerer<'_> {
    /// A class with its methods.
    pub fn class(&mut self, one: &program::Class) -> Struct {
        let hidden = one.hidden();
        let fields = one.fields.iter().enumerate().map(|(at, field)| Field {
            public: is_public(&field.name),
            name: name(&field.name),
            ty: owned(&field.ty),
            value: field
                .default
                .as_ref()
                .filter(|_| one.maker.is_none() && hidden.contains(&at))
                .map(|default| self.owned(&default.value)),
            span: field.span.unwrap_or(one.span),
        });

        let fields = fields.collect();

        let defaults = self.defaults(one);
        let maker = one.maker.as_ref().map(|maker| {
            let made = self.function(&at_once(maker), Some(&one.name));
            let gives = made.gives.map(|gives| match gives.strip_prefix("Result<") {
                Some(rest) => {
                    let error = rest.rsplit_once(", ").map_or(rest, |(_, error)| error);
                    format!("Result<Self, {error}")
                }
                None => "Self".to_owned(),
            });
            Function { public: true, gives, ..made }
        });

        let consts = one.consts.iter().map(|item| self.class_constant(item)).collect();
        let mut methods = self.methods(&one.methods, &one.name);
        let abilities =
            self.abilities(&one.name, &one.generics, &mut methods, &one.kept, one.says, one.span);

        Struct {
            public: is_public(&one.name),
            name: type_name(&one.name),
            written: short(&one.name).to_owned(),
            doc: one.doc.clone(),
            consts,
            fields,
            maker,
            defaults,
            can: self.derivable(&one.name, one.is_equal && !one.says.equal, &one.derives),
            abilities,

            is_error: one.is_error,
            is_shown: false,
            methods: methods.into_iter().map(|(_, method)| method).collect(),
            span: one.span,
        }
    }

    /// What the fields allow Rust to derive.
    pub fn derivable(&self, name: &str, equal: bool, derives: &[String]) -> Vec<String> {
        let mut traits = can(equal, derives);
        if self.has_callback(name, &mut HashSet::new()) {
            traits.retain(|one| one != "Debug");
        }
        traits
    }

    /// Whether any field or variant contains an owned function.
    fn has_callback(&self, name: &str, seen: &mut HashSet<String>) -> bool {
        if !seen.insert(name.to_owned()) {
            return false;
        }
        let fields = self.fields.get(name).into_iter().flatten();
        let variants = self.variants.iter().filter(|((of, _), _)| of == name);
        let parts = variants.flat_map(|(_, fields)| fields.iter().map(|one| &one.ty));

        fields.chain(parts).any(|ty| {
            ty.has(&|one| match one {
                crate::types::Type::Function(_) => true,
                crate::types::Type::Class(name, _) => self.has_callback(name, &mut seen.clone()),
                crate::types::Type::Enum(of) => self.has_callback(&of.name, &mut seen.clone()),
                _ => false,
            })
        })
    }

    /// What each field of a class begins with, if the program can make one without a word. Then Rust can, too.
    fn defaults(&mut self, one: &program::Class) -> Option<Vec<Expr>> {
        if one.maker.is_some() || one.is_error || !one.generics.is_empty() {
            return None;
        }

        let hidden = one.hidden();
        let shown = one.fields.iter().enumerate().filter(|(at, _)| !hidden.contains(at));
        let values = shown.map(|(_, field)| Some(self.owned(&field.default.as_ref()?.value)));
        let values: Option<Vec<Expr>> = values.collect();
        values.filter(|all| !all.is_empty())
    }

    /// Methods of a type, each with the trait that it is for.
    pub fn methods(
        &mut self,
        all: &[program::Function],
        class: &str,
    ) -> Vec<(Option<String>, Function)> {
        let all = all.iter();
        all.map(|one| (one.contract.clone(), self.function(one, Some(class)))).collect()
    }
}

/// What Rust derives for a type, with what the program asks for.
pub fn can(is_equal: bool, derives: &[String]) -> Vec<String> {
    let mut can = vec!["Clone".to_owned(), "Debug".to_owned()];
    if is_equal {
        can.push("PartialEq".to_owned());
    }
    for one in derives {
        if !can.contains(one) {
            can.push(one.clone());
        }
    }
    can
}

/// An `__init__` that only gives each field a value, one after the other, makes the object at once.
fn at_once(maker: &program::Function) -> program::Function {
    let Some((last, lines)) = maker.body.split_last() else {
        return maker.clone();
    };
    let program::StmtKind::Return(Some(made)) = &last.kind else {
        return maker.clone();
    };
    let program::ExprKind::Fields { args, .. } = &made.kind else {
        return maker.clone();
    };

    // Each line is for the next field, and looks at none of them.
    let own: HashSet<VarId> = args.iter().filter_map(program::Expr::root).collect();
    let values = lines.iter().zip(args).filter_map(|(line, arg)| match &line.kind {
        program::StmtKind::Set { var, value, is_first: true } => {
            let is_its = matches!(arg.kind, program::ExprKind::Local(one) if one == *var);
            (is_its && value.vars().is_disjoint(&own)).then(|| value.clone())
        }
        _ => None,
    });

    let values: Vec<program::Expr> = values.collect();
    if values.len() != args.len() || lines.len() != args.len() {
        return maker.clone();
    }

    let mut made = made.clone();
    if let program::ExprKind::Fields { args, .. } = &mut made.kind {
        *args = values;
    }
    let line = program::Stmt { kind: program::StmtKind::Return(Some(made)), span: last.span };
    program::Function { body: vec![line], ..maker.clone() }
}
