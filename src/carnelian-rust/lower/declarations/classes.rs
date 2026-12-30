//! Classes.

use std::collections::{HashMap, HashSet};

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Field, Function, Struct};
use crate::lower::names::{field_name, type_name};
use crate::lower::types::owned;
use crate::lower::values::calls::{has_bytes, wrap_bytes};
use crate::program::{self, is_public, Class, Param, Program, VarId};
use crate::types::{short, Type};

/// Boxed-field and custom-`Drop` lookup tables built once per module.
pub struct BoxedInfo {
    pub fields: HashMap<String, HashSet<String>>,
    pub drops: HashSet<String>,
}

/// Collects boxed fields and classes that emit iterative `Drop`, across own and imported classes.
pub fn boxed_info(program: &Program) -> BoxedInfo {
    let all = || program.classes.iter().chain(&program.others);
    let fields = all()
        .filter(|class| class.fields.iter().any(|field| field.boxed))
        .map(|class| {
            let names = class.fields.iter().filter(|f| f.boxed).map(|f| f.name.clone()).collect();
            (class.name.clone(), names)
        })
        .collect();

    let drops = all()
        .filter(|class| class.fields.iter().any(|field| is_self_boxed(class, field)))
        .map(|class| class.name.clone())
        .collect();
    BoxedInfo { fields, drops }
}

/// Fields that `new` fills in, or `None` where the call fills in all fields in order.
pub fn hidden_fields(program: &Program) -> HashMap<String, Option<Vec<usize>>> {
    let all = program.classes.iter().chain(&program.others);
    all.map(|one| (one.name.clone(), (!one.ordered_fields()).then(|| one.hidden()))).collect()
}

/// Whether `field` holds `Option<Box<Self>>` for `class`.
pub fn is_self_boxed(class: &Class, field: &Param) -> bool {
    field.boxed
        && matches!(
            field.ty.bare(),
            Type::Class(name, args)
                if *name == class.name
                    && args.len() == class.generics.len()
                    && args
                        .iter()
                        .zip(&class.generics)
                        .all(|(a, g)| matches!(a, Type::Param(p) if p.name == g.name))
        )
}

impl Lowerer<'_> {
    /// A class with its methods.
    pub fn class(&mut self, one: &program::Class) -> Struct {
        let fields = self.class_fields(one);
        let self_boxed: Vec<String> = one
            .fields
            .iter()
            .filter(|field| is_self_boxed(one, field))
            .map(|field| field_name(&field.name, one.is_error))
            .collect();
        let auto_eq = one.is_equal && !one.says.equal;
        self.note_shown_error(one);

        let defaults = self.defaults(one);
        let maker = one.maker.as_ref().map(|maker| self.class_maker(maker, &one.name));
        let consts = one.consts.iter().map(|item| self.class_constant(item)).collect();
        let mut methods = self.methods(&one.methods, &one.name);
        let abilities =
            self.abilities(&one.name, &one.generics, &mut methods, &one.kept, one.says, one.span);

        let mut derived = self.derivable(&one.name, auto_eq, &one.derives);
        if !self_boxed.is_empty() {
            derived.retain(|one| !matches!(one.as_str(), "Clone" | "PartialEq"));
        }

        Struct {
            record: Default::default(),
            ordered_fields: one.ordered_fields(),
            public: is_public(&one.name),
            name: type_name(&one.name),
            written: short(&one.name).to_owned(),
            doc: one.doc.clone(),

            consts,
            fields,
            maker,
            defaults,
            can: derived,
            self_boxed,
            auto_eq,
            abilities,

            is_error: one.is_error,
            is_shown: false,
            is_cross_shown: false,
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

    /// Marks a custom-field error class for `crn::Repr` so `Display` matches regular classes.
    fn note_shown_error(&mut self, one: &program::Class) {
        let single_message = one.fields.len() == 1 && one.fields[0].name == "message";
        if one.is_error
            && !one.says.text
            && !one.fields.is_empty()
            && !single_message
            && one.fields.iter().all(|f| self.can_repr(&f.ty, &HashSet::new()))
        {
            self.is_shown(&Type::Class(one.name.clone(), Vec::new()));
        }
    }

    /// Whether every part of `ty` implements `crn::Repr`.
    fn can_repr(&self, ty: &Type, seen: &HashSet<String>) -> bool {
        !ty.has(&|one| match one {
            Type::Rust(_) | Type::Any(..) | Type::Function(_) | Type::None => true,
            Type::Class(name, _) if !seen.contains(name) && !self.shown.custom.contains(name) => {
                let mut next = seen.clone();
                next.insert(name.clone());
                self.fields.get(name).is_some_and(|fs| fs.iter().any(|f| !self.can_repr(f, &next)))
            }

            Type::Enum(of) if !seen.contains(&of.name) => {
                let mut next = seen.clone();
                next.insert(of.name.clone());
                self.variants
                    .iter()
                    .filter(|((owner, _), _)| owner == &of.name)
                    .flat_map(|(_, parts)| parts)
                    .any(|p| !self.can_repr(&p.ty, &next))
            }
            _ => false,
        })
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

    /// Lowers every field of `one`, boxing recursive optional fields.
    fn class_fields(&mut self, one: &program::Class) -> Vec<Field> {
        let hidden = one.hidden();

        one.fields
            .iter()
            .enumerate()
            .map(|(at, field)| {
                let ty = match field.boxed {
                    true => format!("Option<Box<{}>>", owned(field.ty.bare())),
                    false => owned(&field.ty),
                };

                let value = field
                    .default
                    .as_ref()
                    .filter(|_| one.maker.is_none() && hidden.contains(&at))
                    .map(|default| self.box_arg(&default.value, field.boxed));

                let rust = field_name(&field.name, one.is_error);
                let local = self.local_name(&rust);

                let repr_expr = has_bytes(&field.ty).then(|| {
                    let place = if one.name.contains("::") && !is_public(&field.name) {
                        Expr::name("self").method(&format!("__crn_field_{}", field.name), vec![])
                    } else {
                        Expr::Field { of: Box::new(Expr::name("self")), name: rust.clone() }
                            .borrow()
                    };
                    wrap_bytes(place, &field.ty)
                });

                Field {
                    public: is_public(&field.name),
                    name: rust,
                    local,
                    written: field.name.clone(),

                    ty,
                    is_plain: !field.boxed && field.ty.is_plain(),
                    repr_expr,
                    value,
                    span: field.span.unwrap_or(one.span),
                }
            })
            .collect()
    }

    /// Lowers a custom `__init__` into `pub fn new(...) -> Self` (or `Result<Self, _>`).
    fn class_maker(&mut self, maker: &program::Function, class: &str) -> Function {
        let made = self.function(&at_once(maker), Some(class));
        let gives = made.gives.map(|gives| match gives.strip_prefix("Result<") {
            Some(rest) => {
                let error = rest.rsplit_once(", ").map_or(rest, |(_, error)| error);
                format!("Result<Self, {error}")
            }
            None => "Self".to_owned(),
        });
        Function { public: true, gives, ..made }
    }

    /// What each field of a class begins with, if the program can make one without a word. Then Rust can, too.
    fn defaults(&mut self, one: &program::Class) -> Option<Vec<Expr>> {
        if one.maker.is_some() || one.is_error || !one.generics.is_empty() {
            return None;
        }

        let hidden = if one.ordered_fields() { Vec::new() } else { one.hidden() };
        let shown = one.fields.iter().enumerate().filter(|(at, _)| !hidden.contains(at));
        let defaults: Option<Vec<_>> =
            shown.map(|(_, field)| Some((&field.default.as_ref()?.value, field.boxed))).collect();
        let defaults = defaults.filter(|all| !all.is_empty())?;

        let before = self.copies.len();
        let args = defaults.into_iter().map(|(v, boxed)| self.box_arg(v, boxed)).collect();
        for copy in &mut self.copies[before..] {
            copy.span = one.span;
        }
        Some(args)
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
