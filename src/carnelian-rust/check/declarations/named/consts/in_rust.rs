//! Checking that distinct Carnelian declarations do not map to the same Rust identifier.

use std::collections::HashMap;

use crate::check::checker::Checker;
use crate::check::special::rust_name as special_method;
use crate::diagnostics::Kind;
use crate::program::Program;
use crate::source::Span;
use crate::syntax::tree::{self, Item, Name};
use crate::types::rust::{copy_name, rust_ident, RustKind};

impl Checker {
    /// Checks that file constants, functions, types, fields, methods, and type params stay distinct in Rust.
    pub fn consts_in_rust(&mut self, items: &[Item]) {
        let mut values: HashMap<String, &str> = HashMap::new();
        let mut types: HashMap<String, &str> = HashMap::new();

        for item in items {
            if let Item::Function(one) = item {
                let rust = rust_ident(&one.name.text, RustKind::Function);
                self.is_free_in_rust(&one.name, rust, "", &mut values);
                self.type_params_in_rust(&one.generics, &one.name.text);
            }
        }

        for item in items {
            match item {
                Item::Const(one) => {
                    let rust = rust_ident(&one.name.text, RustKind::Const);
                    self.is_free_in_rust(&one.name, rust, "", &mut values);
                }

                Item::Class(one) => {
                    let rust = rust_ident(&one.name.text, RustKind::Type);
                    self.is_free_in_rust(&one.name, rust, "", &mut types);
                    self.class_members_in_rust(one);
                }

                Item::Enum(one) => {
                    let rust = rust_ident(&one.name.text, RustKind::Type);
                    self.is_free_in_rust(&one.name, rust, "", &mut types);
                    self.enum_members_in_rust(one);
                }

                Item::Trait(one) => {
                    let rust = rust_ident(&one.name.text, RustKind::Type);
                    self.is_free_in_rust(&one.name, rust, "", &mut types);
                    self.methods_in_rust(&one.methods, &one.name.text, HashMap::new());
                }

                Item::Alias(one) if one.distinct => {
                    let rust = rust_ident(&one.name.text, RustKind::Type);
                    self.is_free_in_rust(&one.name, rust, "", &mut types);
                }
                _ => {}
            }
        }
    }

    /// Checks one constant of a class or an enum against existing names in Rust.
    pub(super) fn class_const_in_rust<'a>(
        &mut self,
        owner: &str,
        name: &'a Name,
        is_value: bool,
        taken: &mut HashMap<String, &'a str>,
    ) {
        let rust = match is_value {
            true => rust_ident(&name.text, RustKind::Const),
            false => rust_ident(&name.text.to_lowercase(), RustKind::Local),
        };
        if !is_value && taken.get(&rust).is_some_and(|other| *other == "<rust>") {
            let message = format!("`{}` in `{owner}` cannot be `{rust}` in Rust", name.text);
            let write = format!("MY_{}", name.text.to_uppercase());
            return self.wrong_type(name.span, message, "rename it", write);
        }
        self.is_free_in_rust(name, rust, &format!(" in `{owner}`"), taken);
    }

    /// Checks that a `rust:` block sees no local variable whose Rust name is also a file constant.
    pub fn sees_no_constant(&mut self, span: Span) {
        let consts = self.consts.keys().map(|name| rust_ident(name, RustKind::Const));
        if let Some(name) = consts.filter(|name| self.names.contains_key(name)).min() {
            let message = format!("`{name}` is a variable here, and a constant in Rust");
            let write = format!("{} = ...", name.to_lowercase());
            self.wrong_type(span, message, "give the variable another name", write);
        }
    }

    /// Checks that compiler-generated `Any*`, `*Apart`, `apart_*`, and union names do not collide with user items.
    pub fn synthetic_names_in_rust(&mut self, module: &tree::Module, program: &Program) {
        let user_types: HashMap<String, (&str, Span)> = module
            .items
            .iter()
            .filter_map(|item| match item {
                Item::Class(c) => Some(&c.name),
                Item::Enum(e) => Some(&e.name),
                Item::Trait(t) => Some(&t.name),
                Item::Alias(a) if a.distinct => Some(&a.name),
                _ => None,
            })
            .map(|name| (rust_ident(&name.text, RustKind::Type), (name.text.as_str(), name.span)))
            .collect();

        for class in program.classes.iter().filter(|c| !c.is_error) {
            let rust = crate::types::rust::reference(&class.name);
            if !self.classes.contains(&rust) {
                self.refuse_synthetic(&rust, &format!("`{}`", class.name), &user_types);
            }
        }

        self.check_any_synthetics(program, &user_types);
        self.check_union_synthetics(program, &user_types);
    }

    /// Checks `Any<Class>`, `<Trait>Apart`, and `apart_*` names against user declarations.
    fn check_any_synthetics(
        &mut self,
        program: &Program,
        user_types: &HashMap<String, (&str, Span)>,
    ) {
        for class in &program.classes {
            let has_sub =
                program.classes.iter().any(|other| other.parent.as_ref() == Some(&class.name.path));
            if !has_sub && !program.any_classes.contains(&class.name.path) {
                continue;
            }

            let any = match class.name.strip_prefix('_') {
                Some(rest) => format!("_Any{rest}"),
                None => format!("Any{}", class.name),
            };
            self.refuse_synthetic(&any, &format!("`any {}`", class.name), user_types);
            if !program.needs.copies_deeply {
                continue;
            }

            self.refuse_synthetic(
                &format!("{any}Apart"),
                &format!("`any {}`", class.name),
                user_types,
            );

            let copy = copy_name(&any);
            for method in class.methods.iter().filter(|m| method_rust(&m.name) == copy) {
                let message = format!("`{}` is used by Rust for `any {}`", method.name, class.name);
                self.wrong_type(method.span, message, "rename it", format!("my_{}", method.name));
            }
        }

        if !program.needs.copies_deeply {
            return;
        }

        for one in program.traits.iter().filter(|one| !one.has_self) {
            let rust = rust_ident(&one.name, RustKind::Type);
            self.refuse_synthetic(
                &format!("{rust}Apart"),
                &format!("`any {}`", one.name),
                user_types,
            );

            let copy = copy_name(&rust);
            for method in
                one.needed.iter().chain(&one.methods).filter(|m| method_rust(&m.name) == copy)
            {
                let message = format!("`{}` is used by Rust for `any {}`", method.name, one.name);
                self.wrong_type(method.span, message, "rename it", format!("my_{}", method.name));
            }
        }
    }

    /// Checks generated union enum names against user-declared types in the same file.
    fn check_union_synthetics(
        &mut self,
        program: &Program,
        user_types: &HashMap<String, (&str, Span)>,
    ) {
        for one in program.enums.iter().filter(|one| one.ty.union().is_some()) {
            let rust = rust_ident(&one.name, RustKind::Type);
            self.refuse_synthetic(&rust, &format!("`{}`", one.ty), user_types);
        }
    }

    /// Emits a name diagnostic if a user-declared type has the synthetic Rust name `rust`.
    fn refuse_synthetic(
        &mut self,
        rust: &str,
        reason: &str,
        user_types: &HashMap<String, (&str, Span)>,
    ) {
        if let Some((written, span)) = user_types.get(rust) {
            let message = format!("`{written}` is used by Rust for {reason}");
            self.wrong_type(*span, message, "rename it", format!("My{written}"));
        }
    }

    /// Checks a class's fields, methods, and generic type parameters for Rust name collisions.
    fn class_members_in_rust(&mut self, one: &tree::Class) {
        let is_error = self.errors.contains(&one.name.text);
        let inside = format!(" in `{}`", one.name.text);
        let mut fields: HashMap<String, &str> = HashMap::new();
        for field in &one.fields {
            let rust = if is_error && field.name.text == "cause" {
                "cause_".to_owned()
            } else {
                rust_ident(&field.name.text, RustKind::Field)
            };
            self.is_free_in_rust(&field.name, rust, &inside, &mut fields);
        }

        self.methods_in_rust(&one.methods, &one.name.text, HashMap::new());
        self.type_params_in_rust(&one.generics, &one.name.text);
    }

    /// Checks an enum's variants, variant fields, and methods for Rust name collisions.
    fn enum_members_in_rust(&mut self, one: &tree::Enum) {
        let inside = format!(" in `{}`", one.name.text);
        let mut variants: HashMap<String, &str> = HashMap::new();
        for variant in &one.variants {
            let rust = rust_ident(&variant.name.text, RustKind::Variant);
            self.is_free_in_rust(&variant.name, rust, &inside, &mut variants);

            let mut parts: HashMap<String, &str> = HashMap::new();
            let in_variant = format!(" in `{}.{}`", one.name.text, variant.name.text);
            for part in &variant.parts {
                let rust = rust_ident(&part.name.text, RustKind::Field);
                self.is_free_in_rust(&part.name, rust, &in_variant, &mut parts);
            }
        }

        self.methods_in_rust(&one.methods, &one.name.text, variants);
    }

    /// Checks methods against one another and any variants of the same enum.
    fn methods_in_rust<'a>(
        &mut self,
        methods: &'a [tree::Function],
        owner: &str,
        mut seen: HashMap<String, &'a str>,
    ) {
        let inside = format!(" in `{owner}`");
        for method in methods {
            self.type_params_in_rust(&method.generics, &method.name.text);
            if special_method(&method.name.text) != method.name.text {
                continue;
            }
            let rust = rust_ident(&method.name.text, RustKind::Method);
            self.is_free_in_rust(&method.name, rust, &inside, &mut seen);
        }
    }

    /// Checks generic type parameters for escaped Rust name collisions.
    fn type_params_in_rust(&mut self, params: &[tree::Generic], owner: &str) {
        let inside = format!(" in `{owner}`");
        let mut seen: HashMap<String, &str> = HashMap::new();
        for param in params {
            if param.name.text == "Self" {
                let message = "`Self` cannot be the name of a type parameter".to_owned();
                self.wrong_type(param.name.span, message, "rename it", "T".to_owned());
                continue;
            }
            let rust = rust_ident(&param.name.text, RustKind::TypeParam);
            self.is_free_in_rust(&param.name, rust, &inside, &mut seen);
        }
    }

    /// Takes the name `rust` for a declaration, or reports what already has it.
    fn is_free_in_rust<'a>(
        &mut self,
        name: &'a Name,
        rust: String,
        inside: &str,
        taken: &mut HashMap<String, &'a str>,
    ) {
        let text = name.text.as_str();
        if let Some(other) = taken.get(&rust).filter(|other| **other != text) {
            let message = format!("`{text}` and `{other}`{inside} would both be `{rust}` in Rust");
            self.wrong(Kind::Name, name.span, message);
        }
        taken.entry(rust).or_insert(text);
    }
}

/// The Rust name of a method, accounting for special dunder mappings.
fn method_rust(name: &str) -> String {
    let special = special_method(name);
    if special != name {
        special.to_owned()
    } else {
        rust_ident(name, RustKind::Method)
    }
}
