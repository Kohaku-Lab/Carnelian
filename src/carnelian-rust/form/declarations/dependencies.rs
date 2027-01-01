//! The types, traits and conversions a file needs from the declarations it uses.

use std::collections::{BTreeMap, BTreeSet};

use crate::form::declarations::file::File;
use crate::form::nicer::Nicer;
use crate::form::rust::{Expr, Function, Helper, Module, Standard, StmtKind};
use crate::form::tidy::each_block;
use crate::layout;
use crate::program::{is_public, ExprKind, Program, Stmt};
use crate::source::SourceFile;
use crate::types::Size;

/// A standard module defines a public union only if it is not shared with the outer file. What errors keep of
/// those before them is always that of the outer file.
pub(super) fn library(
    program: &Program,
    mut build: impl FnMut(&Program, &SourceFile) -> Module,
) -> BTreeMap<String, Standard> {
    let mut result = BTreeMap::new();
    for (path, unit) in &program.library {
        let (standard, source) = unit.as_ref();
        let mut module = build(standard, source);
        let outer = vec!["super"; path.split('/').count() + 1].join("::");

        for (item, rust) in standard.enums.iter().zip(&mut module.enums) {
            let Some(union) = &mut rust.union else { continue };
            if program.enums.iter().any(|one| one.ty == item.ty) {
                union.from = Some(outer.clone());
            }
        }

        module.context_owner = module.needs.contexts.then_some(outer);
        let definition = Standard::Defined(Box::new((module, source.clone())));
        result.insert(path.clone(), definition);
    }
    result
}

/// Imported traits whose methods are used in this block or one of its branches.
fn imports(program: &Program, lines: &[Stmt], traits: &mut BTreeSet<String>) {
    for line in lines {
        for value in line.values() {
            value.walk(&mut |one| {
                if let ExprKind::CallMethod { class, name, .. } = &one.kind {
                    if let Some(path) = program.brought.get(&(class.clone(), name.clone())) {
                        traits.insert(layout::type_name(path));
                    }
                }
            });
        }

        for block in line.blocks() {
            imports(program, block, traits);
        }
    }
}

/// Whether a Rust type names this module's parse failure, including in a callback.
fn mentions_parse(ty: &str) -> bool {
    ty.split(|c: char| !c.is_alphanumeric() && c != '_' && c != ':')
        .any(|path| path == "crn::ParseError")
}

/// A signature that makes the parse error part of the module's interface.
fn exposes_parse(one: &Function) -> bool {
    one.gives.as_deref().is_some_and(mentions_parse)
        || one.params.iter().any(|p| mentions_parse(&p.ty))
}

impl File<'_> {
    /// A helper type visible through a public result, argument, field or variant.
    fn shows_parse(&self, module: &Module) -> bool {
        let public = |one: &Function| one.public && !one.is_test && exposes_parse(one);
        if module.functions.iter().any(public) {
            return true;
        }
        if self
            .errors
            .sets
            .iter()
            .any(|set| set.public && set.errors.iter().any(|(_, ty)| mentions_parse(ty)))
        {
            return true;
        }

        for class in module.structs.iter().filter(|one| one.public) {
            if class.fields.iter().any(|f| f.public && mentions_parse(&f.ty))
                || class.methods.iter().chain(&class.maker).any(public)
            {
                return true;
            }
        }

        for one in module.enums.iter().filter(|one| one.public) {
            let mut fields = one.variants.iter().flat_map(|v| &v.fields);
            if fields.any(|f| mentions_parse(&f.ty)) || one.methods.iter().any(public) {
                return true;
            }
        }

        module
            .contracts
            .iter()
            .any(|one| one.public && one.needed.iter().chain(&one.methods).any(exposes_parse))
            || module.added.iter().any(|one| one.methods.iter().any(exposes_parse))
    }
}

impl File<'_> {
    /// Finishes the module after all declarations and bodies have recorded their helpers.
    pub fn dependencies(&mut self, result: &mut Module, source: &SourceFile) {
        let program = self.program;
        let mut traits = BTreeSet::new();
        if self.shows_parse(result) {
            result.shows.push("ParseError");
            self.helpers.insert(Helper::ParseError);
        }
        if !program.brought.is_empty() {
            for (function, _) in program.all_functions() {
                imports(program, &function.body, &mut traits);
            }
        }

        if result.structs.iter().any(|one| one.owns_parts)
            || program.needs.owns_objects
            || !program.needs.placed.is_empty()
        {
            traits.insert(layout::PARTS.to_owned());
        }
        if program.serde_collections {
            traits.insert("carnelian_std::serde".to_owned());
        }
        result.uses = traits.into_iter().collect();
        result.callbacks = aliases(result, &source.text);

        for (name, ty) in &program.distinct {
            let rust = layout::type_name(name);
            if self.shown.contains(name) {
                result.shown_distinct.insert(rust.clone());
            }
            if !ty.is_key() {
                self.helpers.insert(Helper::FloatText);
            }
            result.distinct.push((rust, layout::stored(ty), is_public(name)));
        }

        self.shown_in_other_files(result);
        if program.needs.goes_round && self.helpers.remove(&Helper::ReprShared) {
            self.helpers.insert(Helper::ReprRound);
        }
    }

    /// Imported records whose representations are written in this module.
    fn shown_in_other_files(&mut self, result: &mut Module) {
        for (class, made) in self.program.classes.iter().zip(&mut result.structs) {
            self.show_class(class, made);
        }
        for (one, made) in self.program.enums.iter().zip(&mut result.enums) {
            self.show_enum(one, made);
        }

        for class in &self.program.others {
            if self.shown.contains(&class.name.path) {
                let mut made = self.class(class);
                self.show_class(class, &mut made);
                result.shown_structs.push(made);
            }
        }

        for one in &self.program.other_enums {
            if self.shown.contains(&one.name) {
                let mut made = self.enumeration(one);
                self.show_enum(one, &mut made);
                result.shown_enums.push(made);
            }
        }
    }
}

/// Short local aliases for repeated, closed callable types. References keep their indirection.
fn aliases(module: &mut Module, source: &str) -> Vec<(String, String)> {
    let locals = Nicer::chosen().names;
    let mut counts = BTreeMap::<String, usize>::new();
    signatures(module, locals, |ty| {
        *counts.entry(ty.to_owned()).or_default() += 1;
        None
    });
    let names = (1..).map(|n| format!("Callback{n}")).filter(|name| !source.contains(name));
    let repeated = counts.into_iter().filter(|(_, count)| *count > 1).map(|(ty, _)| ty);
    let aliases: BTreeMap<_, _> = repeated.zip(names).collect();
    if aliases.is_empty() {
        return Vec::new();
    }

    signatures(module, locals, |ty| aliases.get(ty).map(String::as_str));
    aliases.into_iter().map(|(ty, name)| (name, ty)).collect()
}

/// A callable whose type names have the same meaning at module and function scope.
pub(super) fn closed(ty: &str) -> bool {
    let Some(signature) = ty.strip_prefix("std::rc::Rc<dyn Fn(") else { return false };
    let names = signature.split([' ', '(', ')', ',', '<', '>', '-', '&']);
    names.filter(|word| !word.is_empty()).all(|name| {
        matches!(name, "bool" | "i64" | "f64" | "str" | "String" | "Vec" | "Option")
            || Size::named(name).is_some()
    })
}

/// Closed signatures occurring in fields, function heads and local bindings.
fn signatures<'a>(
    module: &mut Module,
    locals: bool,
    mut visit: impl FnMut(&str) -> Option<&'a str>,
) {
    let mut check = |slot: &mut String| {
        let mut ty = slot.strip_prefix('&').unwrap_or(slot);
        if locals {
            while let Some(inner) = ty.strip_prefix("Vec<").and_then(|t| t.strip_suffix('>')) {
                ty = inner;
            }
        }

        if closed(ty) {
            if let Some(name) = visit(ty) {
                *slot = slot.replacen(ty, name, 1);
            }
        }
    };

    let mut functions = module.functions.iter_mut().collect::<Vec<_>>();
    for class in module.structs.iter_mut().filter(|c| c.abilities.args.is_empty()) {
        class.fields.iter_mut().for_each(|f| check(&mut f.ty));
        functions.extend(class.methods.iter_mut());
        if locals {
            functions.extend(class.maker.iter_mut());
        }
    }

    for f in functions.into_iter().filter(|f| f.generics.is_empty() && !f.is_test) {
        f.params.iter_mut().for_each(|p| check(&mut p.ty));
        f.gives.iter_mut().for_each(&mut check);
        if !locals {
            continue;
        }

        f.wrapped.iter_mut().for_each(&mut check);
        each_block(&mut f.body, &mut |lines| {
            for line in lines {
                let StmtKind::Let { ty: Some(ty), value, .. } = &mut line.kind else { continue };
                // An inline closure has no type annotation at its binding.
                if !matches!(value, Some(Expr::Function { .. })) {
                    check(ty);
                }
            }
        });
    }
}
