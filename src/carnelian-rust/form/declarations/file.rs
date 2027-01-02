//! The declarations in one source file, with their expressions and function bodies.

use std::collections::{BTreeMap, BTreeSet};

use crate::form::declarations::dependencies::library;
use crate::form::declarations::errors::Errors;
use crate::form::fixed::{fixed, passed_on};
use crate::form::rust::{self, Helper};
use crate::form::words::Words;
use crate::homes::Home;
use crate::layout;
use crate::program::{self, is_public, Program, Variable};
use crate::source::SourceFile;
use crate::types::Type;

/// The body of a function in the context of its owner, if any.
type Body<'a> = dyn FnMut(
        &program::Function,
        Option<&str>,
        &mut rust::Function,
        &mut BTreeSet<Helper>,
        &mut BTreeSet<String>,
    ) + 'a;

/// A value in a declaration, such as a default or a constant.
type Value<'a> = dyn FnMut(&program::Expr, &[Variable], &mut BTreeSet<Helper>) -> rust::Expr + 'a;

/// The names and helpers shared by every declaration of a file.
pub(super) struct File<'a> {
    pub program: &'a Program,
    pub path: &'a str,
    pub helpers: BTreeSet<Helper>,
    pub shown: BTreeSet<String>,
    pub errors: Errors,
    pub body: &'a mut Body<'a>,
    value: &'a mut Value<'a>,
}

/// Builds a Rust module, handing the body writer each function with its parameter and result types.
pub fn module(
    program: &Program,
    source: &SourceFile,
    stands_alone: bool,
    mut body: impl FnMut(
        &program::Function,
        Option<&str>,
        &mut rust::Function,
        &mut BTreeSet<Helper>,
        &mut BTreeSet<String>,
    ),

    mut value: impl FnMut(&program::Expr, &[Variable], &mut BTreeSet<Helper>) -> rust::Expr,
    standard: impl FnMut(&Program, &SourceFile) -> rust::Module,
) -> rust::Module {
    let mut helpers = BTreeSet::new();
    let mut words = Words::new(program, &mut helpers);
    words.declarations();
    let shown = words.shown_types;

    let writer = File {
        program,
        path: source.name.as_str(),
        helpers,
        shown,
        errors: Errors::new(program),
        body: &mut body,
        value: &mut value,
    };

    let mut result = rust::Module {
        library: library(program, standard),
        stands_alone,
        doc: program.doc.clone(),
        copied: program.copied.clone(),
        needs: program.needs.clone(),
        pointers: rust::Pointers::of(&program.needs),
        ..rust::Module::default()
    };

    writer.fill(&mut result, source);
    result
}

impl File<'_> {
    /// A private entry with the same checked body and a slice in each borrowed position.
    fn buffer_entries(&mut self, result: &mut rust::Module) {
        use crate::program::BufferAccess::{Live, Read, Write};
        for one in &self.program.functions {
            let Some(plan) = self.program.buffers.get(&one.name) else { continue };
            if !plan.borrows() {
                continue;
            }

            let mut copy = one.clone();
            for (&i, (_, access)) in &plan.inputs {
                if matches!(access, Read | Write) {
                    copy.params[i].is_view = true;
                    copy.vars[i].is_view = true;
                }
            }

            let mut made = self.head(&copy, None);
            made.name.clone_from(&plan.entry);
            (self.body)(&copy, None, &mut made, &mut self.helpers, &mut self.shown);

            for (&i, (scalar, access)) in &plan.inputs {
                if matches!(access, Write) {
                    made.params[i].ty = format!("&mut [{scalar}]");
                } else if matches!(access, Live) {
                    made.params[i].ty = format!("&python::crn::arrays::Live<'_, {scalar}>");
                }
            }

            made.python_only = true;
            made.public = false;
            made.is_spare = true;
            result.functions.push(made);
        }
    }

    /// Adds declarations before collecting what the file needs to use them.
    fn fill(mut self, result: &mut rust::Module, source: &SourceFile) {
        let program = self.program;
        result.consts = self.constants(&program.consts);
        result.contracts = program.traits.iter().map(|one| self.contract(one)).collect();
        result.added = program.added.iter().map(|one| self.added(one)).collect();
        result.structs = program.classes.iter().map(|one| self.class(one)).collect();
        result.enums = program.enums.iter().map(|one| self.enumeration(one)).collect();
        result.functions = program.functions.iter().map(|one| self.function(one, None)).collect();

        for one in &program.functions {
            if one.is_async && program.needs.cancellable.contains(&one.name) {
                result.functions.push(self.cancellable(one, None));
            }
            if let Some(name) = program.threaded_makers.get(&one.name) {
                let mut copy = one.clone();
                copy.name.clone_from(name);
                result.functions.push(self.function(&copy, None));
            }
        }

        if program.needs.goes_to_python {
            self.buffer_entries(result);
        }
        crate::form::handlers::entries(program, result);
        result.parents = program.needs.tests_types.then(|| parents(program));

        self.show_families();
        self.dependencies(result, source);
        result.error_sets = self.errors.sets;
        result.helpers = self.helpers;
    }
}

/// The parent handle for every class that can be named by a type test.
fn parents(program: &Program) -> BTreeMap<String, String> {
    let all = program.classes.iter().chain(&program.others);
    let names: BTreeMap<_, _> =
        all.clone().map(|c| (&c.name.path, layout::handle_name(&c.name))).collect();
    all.filter_map(|c| Some((layout::handle_name(&c.name), names.get(c.parent.as_ref()?)?.clone())))
        .collect()
}

/// The unwrapped defaults available to a Python caller, keyed by the checked expression's site.
pub fn defaults(
    program: &Program,
    helpers: &mut BTreeSet<Helper>,
    mut value: impl FnMut(&program::Expr, &[Variable], &mut BTreeSet<Helper>) -> rust::Expr,
) -> BTreeMap<usize, rust::Expr> {
    let functions =
        program.functions.iter().filter(|one| one.is_python).flat_map(|one| &one.params);

    let classes = program.classes.iter().filter(|one| one.is_python).flat_map(|one| {
        let methods = one.maker.iter().chain(&one.methods);
        one.fields.iter().chain(methods.flat_map(|f| &f.params))
    });
    let enums = program.enums.iter().filter(|one| one.is_python).flat_map(|one| {
        let fields = one.variants.iter().flat_map(|v| &v.parts);
        fields.chain(one.methods.iter().flat_map(|f| &f.params))
    });

    let mut result = BTreeMap::new();
    for param in functions.chain(classes).chain(enums) {
        let Some(default) = &param.default else { continue };
        let expr = &default.value;
        let inner = match &expr.kind {
            program::ExprKind::Own(inner) | program::ExprKind::View(inner) => inner,
            _ => expr,
        };
        result.entry(expr.span.start).or_insert_with(|| value(inner, &[], helpers));
    }
    result
}

impl File<'_> {
    /// Constants are eager where the checked expression is a Rust constant.
    pub fn constants(&mut self, values: &[program::Const]) -> Vec<rust::Const> {
        values
            .iter()
            .map(|one| {
                let is_made = !one.value.is_static_value();

                let ty = &one.value.ty;
                let written = match (is_made, ty) {
                    (false, Type::Str) => "&str".to_owned(),
                    (false, Type::Bytes) => "&[u8]".to_owned(),
                    _ => layout::stored(ty),
                };

                let value = passed_on(self.program, &one.value)
                    .or_else(|| fixed(self.program, &one.value).filter(|_| !is_made));
                let value = match value {
                    Some(value) => value,
                    None => (self.value)(&one.value, &one.vars, &mut self.helpers),
                };

                rust::Const {
                    name: layout::const_name(&one.name),
                    public: is_public(&one.name),
                    ty: written,
                    value,
                    is_made,
                    initialization: layout::initialization(self.program, one),
                    thread_local: is_made
                        && !layout::abilities(self.program, ty, Home::Shared).send,
                    for_python: self.program.needs.goes_to_python
                        && layout::goes_between_threads(self.program, ty),

                    is_forward: matches!(
                        one.value.kind,
                        program::ExprKind::ClassConst { lazy: true, .. }
                    ),
                    span: one.span,
                }
            })
            .collect()
    }

    /// A checked default expression or a call of its factory.
    pub fn default_value(&mut self, one: &program::Param) -> Option<rust::Expr> {
        let value = &one.default.as_ref()?.value;
        if matches!(one.ty, Type::Own(_)) {
            let value = match &value.kind {
                program::ExprKind::Own(inner) => inner,
                _ => value,
            };

            match &value.kind {
                program::ExprKind::Nothing => return Some(rust::Expr::name("None")),
                program::ExprKind::List(items) if items.is_empty() => {
                    return Some(rust::Expr::NoItems)
                }
                program::ExprKind::Dict(items) if items.is_empty() => {
                    return Some(rust::Expr::NoEntries)
                }

                program::ExprKind::Set(items) if items.is_empty() => {
                    return Some(rust::Expr::NoMembers)
                }
                _ => {}
            }
        }
        Some((self.value)(value, &[], &mut self.helpers))
    }
}
