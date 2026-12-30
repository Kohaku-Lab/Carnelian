//! The types, traits and conversions a file needs from the declarations it uses.

use std::collections::{BTreeMap, BTreeSet};

use crate::form::declarations::file::File;
use crate::form::rust::{Helper, Module, Standard};
use crate::layout;
use crate::program::{is_public, ExprKind, Program, Stmt};
use crate::source::SourceFile;

/// A standard module defines a public union only if it is not shared with the outer file.
pub(super) fn library(
    program: &Program,
    mut build: impl FnMut(&Program, &SourceFile) -> Module,
) -> BTreeMap<String, Standard> {
    let mut result = BTreeMap::new();
    for (path, unit) in &program.library {
        let (standard, source) = unit.as_ref();
        let mut module = build(standard, source);
        for (item, rust) in standard.enums.iter().zip(&mut module.enums) {
            let Some(union) = &mut rust.union else { continue };
            if program.enums.iter().any(|one| one.ty == item.ty) {
                union.from = Some(vec!["super"; path.split('/').count() + 1].join("::"));
            }
        }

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

impl File<'_> {
    /// Finishes the module after all declarations and bodies have recorded their helpers.
    pub fn dependencies(&mut self, result: &mut Module, source: &SourceFile) {
        let program = self.program;
        let mut traits = BTreeSet::new();
        for (function, _) in program.all_functions() {
            if result.shows.is_empty() && function.raises.iter().any(|e| e == "ParseError") {
                result.shows.push("ParseError");
            }
            if !program.brought.is_empty() {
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

        if !result.shows.is_empty() {
            self.helpers.insert(Helper::ParseError);
        }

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
    let mut repeated = BTreeMap::<String, Vec<&mut String>>::new();
    let mut slots = Vec::new();
    let mut functions = module.functions.iter_mut().collect::<Vec<_>>();
    for class in module.structs.iter_mut().filter(|c| c.abilities.args.is_empty()) {
        slots.extend(class.fields.iter_mut().map(|f| &mut f.ty));
        functions.extend(class.methods.iter_mut());
    }

    for function in functions {
        if function.generics.is_empty() && !function.is_test {
            slots.extend(function.params.iter_mut().map(|p| &mut p.ty));
            slots.extend(function.gives.iter_mut());
        }
    }
    for slot in slots {
        let stored = slot.strip_prefix('&').unwrap_or(slot);
        if stored.starts_with("std::rc::Rc<dyn Fn(") {
            repeated.entry(stored.to_owned()).or_default().push(slot);
        }
    }

    let mut names = (1..).map(|n| format!("Callback{n}")).filter(|name| !source.contains(name));
    let mut aliases = Vec::new();
    for (signature, slots) in repeated.into_iter().filter(|(_, slots)| slots.len() > 1) {
        let Some(name) = names.next() else { break };
        for slot in slots {
            *slot = if slot.starts_with('&') { format!("&{name}") } else { name.clone() };
        }
        aliases.push((name, signature));
    }
    aliases
}
