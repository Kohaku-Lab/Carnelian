//! What the types of a module are, and what its functions take and give.

use crate::check::checker::{Checker, Head};
use crate::check::declarations::Contract;
use crate::check::special::says_a_number;
use crate::diagnostics::Kind;
use crate::syntax::tree::{self, Item};

/// A top-level function whose only return is one unchanged input. Earlier expressions
/// may have effects, but cannot rebind it. Callers still evaluate the call each time.
fn projected_input(item: &Item) -> Option<(String, usize)> {
    let Item::Function(f) = item else { return None };
    let (last, before) = f.body.split_last()?;
    if f.is_async
        || !f.decorators.is_empty()
        || !f.raises.is_empty()
        || !before.iter().all(|s| matches!(s.kind, tree::StmtKind::Value(_) | tree::StmtKind::Pass))
    {
        return None;
    }

    let tree::StmtKind::Return(Some(value)) = &last.kind else { return None };
    let name = value.name()?;
    let at = f.params.iter().position(|p| p.name.text == name)?;
    Some((f.name.text.clone(), at))
}

impl Checker {
    /// What the types are, and what each function takes and gives.
    pub(super) fn all_heads(&mut self, module: &tree::Module) -> Vec<Option<Head>> {
        self.template_fields();

        // The names of the types, then what a call can find.
        for item in &module.items {
            self.is_first(item);
            self.class_name(item);
            self.hashed.extend(says_a_number(item).map(|one| one.name.text.clone()));
            if let Item::Trait(one) = item {
                self.free_for_a_type(&one.name);
                self.traits.insert(one.name.text.clone(), Contract::first(one));
            }
        }

        self.errors_below(&module.items);
        self.name_classes();
        self.builtin_errors();
        for item in &module.items {
            if let Item::Class(one) = item {
                let open = self.type_params(&one.generics);
                self.is_simple_enough(one);
                self.open_classes.insert(one.name.text.clone(), open);
            }
        }
        self.type_names(&module.items);

        let mut heads = self.heads_of_items(module);
        self.projections_of_inputs = module.items.iter().filter_map(projected_input).collect();
        self.mark_boxed_fields(module, &mut heads);
        self.refuse_endless(module);
        self.refuse_growing(module);
        self.what_types_have(module);
        for (item, head) in module.items.iter().zip(&heads) {
            self.for_python(item, head.as_ref());
            self.finds_an_equal(item);
            self.shows_no_private_type(item);
        }
        heads
    }

    /// What can be called, and what the values of the whole file are.
    fn heads_of_items(&mut self, module: &tree::Module) -> Vec<Option<Head>> {
        // Values of the whole file may be ones of an enum, and defaults may be such values.
        for item in &module.items {
            if let Item::Enum(one) = item {
                self.enum_heads(one);
            }
        }

        self.initial_values(module);
        self.all_class_constants(&module.items);
        self.consts_in_rust(&module.items);
        self.methods.retain(|(owner, _), _| !self.declared.contains(owner));

        let heads: Vec<Option<Head>> = module.items.iter().map(|item| self.head(item)).collect();
        for item in &module.items {
            match item {
                Item::Trait(one) => self.contract(one),
                Item::Class(one) => {
                    let open = self.open_classes[&one.name.text].clone();
                    self.with_open(&open, |checker| {
                        checker.method_heads(&one.name, &one.fields, &one.methods);
                    });
                }
                Item::Enum(one) => self.method_heads(&one.name, &[], &one.methods),

                Item::Alias(one) if one.distinct => {
                    self.type_of(&one.ty);
                }
                Item::Implement(one) => self.implements_far(one),
                _ => {}
            }
        }
        heads
    }

    /// Which traits each type has, and what `with` does with it.
    fn what_types_have(&mut self, module: &tree::Module) {
        for item in &module.items {
            match item {
                Item::Class(one) => self.enters(&one.name.text, &one.methods),
                Item::Enum(one) => self.enters(&one.name.text, &one.methods),
                _ => {}
            }
        }

        // Which types have which traits is known only with the methods of all.
        for item in &module.items {
            match item {
                Item::Class(one) => {
                    let bases = [one.bases.as_slice(), one.added.as_slice()].concat();
                    self.has_traits(&one.name, &bases, &one.methods);
                }
                Item::Enum(one) => self.has_traits(&one.name, &one.contracts, &one.methods),
                Item::Implement(one) => self.has_traits_far(one),
                _ => {}
            }
        }
    }

    /// Registers function and constructor signatures needed to check an initializer.
    pub fn constructor_heads(&mut self, value: &tree::Expr, module: &tree::Module) {
        value.walk(&mut |node| {
            let tree::ExprKind::Call { callee, .. } = &node.kind else { return };
            if let tree::ExprKind::Attribute { name, .. } = &callee.kind {
                self.initializer_methods(module, &name.text);
                return;
            }
            let tree::ExprKind::Name(name) = &callee.kind else { return };
            if self.heads.contains_key(name) {
                return;
            }

            if let Some(item) = module.items.iter().find(|item| item.name().text == *name) {
                self.head(item);
            }
        });
    }

    /// The methods an initializer can call before ordinary function bodies are checked.
    fn initializer_methods(&mut self, module: &tree::Module, name: &str) {
        for item in &module.items {
            let (owner, methods) = match item {
                Item::Class(one) => (&one.name, &one.methods),
                Item::Enum(one) => (&one.name, &one.methods),
                _ => continue,
            };
            let key = (owner.text.clone(), name.to_owned());
            if self.methods.contains_key(&key) {
                continue;
            }
            let Some(method) = methods.iter().find(|m| m.name.text == name) else { continue };

            self.head(item);
            let open = self.open_classes.get(&owner.text).cloned().unwrap_or_default();
            self.with_open(&open, |checker| {
                checker.method_heads(owner, &[], std::slice::from_ref(method));
            });
        }
    }

    /// What a class or a function takes and gives.
    fn head(&mut self, item: &Item) -> Option<Head> {
        let head = match item {
            Item::Class(_) | Item::Function(_) if self.heads.contains_key(&item.name().text) => {
                return self.heads.get(&item.name().text).cloned();
            }
            Item::Class(class) => self.class_head(class),
            Item::Function(function) => {
                self.list_annotations(function);
                self.function_head(function)
            }
            _ => return None,
        };

        let name = item.name().text.clone();
        self.heads.entry(name).or_insert_with(|| head.clone());
        Some(head)
    }

    /// Checks that no two declarations have one name. A use means the first.
    fn is_first(&mut self, item: &Item) {
        let name = item.name();
        if matches!(item, Item::Implement(_)) {
            return;
        }
        if !self.declared.insert(name.text.clone()) || self.taken.contains_key(&name.text) {
            let message = format!("there is another `{}` above", name.text);
            self.wrong(Kind::Name, name.span, message);
        }
    }
}
