//! Traits, extensions, and the methods a class or enum supplies for each trait.

use std::collections::BTreeSet;

use crate::check::methods_name;
use crate::form::declarations::file::File;
use crate::form::declarations::functions::{bound, brackets};
use crate::form::nicer::Nicer;
use crate::form::rust;
use crate::homes::{name_of, Home};
use crate::layout;
use crate::program::{self, is_public, Says};
use crate::source::Span;
use crate::types::{Type, TypeParam};

/// A read-only text extension can be called on a slice as well as a String.
pub fn on_str(one: &program::Added) -> bool {
    one.ty == Type::Str
        && one.contract.is_none()
        && one.methods.iter().all(|f| f.receiver == Some(program::Mode::Read))
        && Nicer::chosen().texts
}

impl File<'_> {
    /// Required and provided methods of a trait.
    pub fn contract(&mut self, one: &program::Trait) -> rust::Contract {
        let needed = one.needed.iter().map(|func| self.head(func, Some(&one.name))).collect();
        rust::Contract {
            public: is_public(&one.name),
            name: layout::type_name(&one.name),
            doc: one.doc.clone(),
            needed,
            methods: one.methods.iter().map(|func| self.function(func, Some(&one.name))).collect(),

            has_any: !one.has_self,
            is_copied: !self.program.uncopied.contains(&one.name),
            runtime: (self.path == "std/sqlite.crn" && one.name == "SqlValue")
                .then_some("carnelian_std::sqlite::SqlValue"),
            span: one.span,
        }
    }

    /// An implementation for a type that already exists outside this file.
    pub fn added(&mut self, one: &program::Added) -> rust::Added {
        let methods = one.methods.iter().map(|f| self.function(f, Some(&one.key)));
        let name = one.contract.as_deref().map(layout::type_name);
        rust::Added {
            name: name.unwrap_or_else(|| methods_name(&one.key)),
            is_own: one.contract.is_none(),
            of: if on_str(one) { "str".into() } else { layout::rust(&one.ty, Home::Own) },
            methods: methods.collect(),
            span: one.span,
        }
    }

    /// A method shared with a class above also has a place in that family's trait.
    fn also_in_family(&self, class: &str, method: &program::Function) -> bool {
        let mut classes = self.program.classes.iter().chain(&self.program.others);
        let mut next = classes.find(|one| one.name.path == class);
        while let Some(parent) = next.and_then(|one| one.parent.as_deref()) {
            next = self
                .program
                .classes
                .iter()
                .chain(&self.program.others)
                .find(|c| c.name.path == parent);

            if self.program.parents.contains(parent)
                && next.is_some_and(|c| {
                    c.methods.iter().any(|m| m.contract.is_none() && m.name == method.name)
                })
            {
                return true;
            }
        }
        false
    }

    /// Separates inherent methods from trait implementations, including marker traits.
    pub fn methods(
        &mut self,
        class: &str,
        kept: &BTreeSet<String>,
        methods: &[program::Function],
        abilities: &mut rust::Abilities,
    ) -> Vec<rust::Function> {
        let mut own = Vec::new();
        let mut contracts = std::collections::BTreeMap::new();
        for name in kept {
            contracts.insert(layout::type_name(name), Vec::new());
        }

        for method in methods {
            let mut made = self.function(method, Some(class));
            if method.name == "__eq__" {
                abilities.equal_apart = made.apart.clone();
            }

            match &method.contract {
                Some(name) => {
                    let contract = layout::type_name(name);
                    if self.also_in_family(class, method) {
                        own.push(forward(&contract, &made));
                    }
                    contracts.entry(contract).or_default().push(made);
                }

                None => {
                    made.public |= is_public(&made.name);
                    own.push(made);
                    let key = name_of(&method.name, Some(class));
                    if method.is_async && self.program.needs.cancellable.contains(&key) {
                        let mut branch = self.cancellable(method, Some(class));
                        branch.public = is_public(&method.name);
                        own.push(branch);
                    }
                }
            }
        }

        abilities.contracts = contracts.into_iter().collect();
        own
    }
}

/// The inherent method calls the specific implementation also used by the family.
fn forward(contract: &str, method: &rust::Function) -> rust::Function {
    let mut result = method.clone();
    result.public = true;
    result.anywhere = None;
    let mut args = vec![rust::Expr::name("self")];
    args.extend(method.params.iter().map(|p| rust::Expr::Name(p.name.clone())));
    let function = format!("<Self as {contract}>::{}", method.name);
    let value = rust::Expr::Call { function, args };
    result.body = vec![rust::Stmt { span: method.span, kind: rust::StmtKind::Return(Some(value)) }];
    result
}

/// Traits supplied by a type's special methods and the bounds on its open types.
pub(super) fn abilities(
    name: String,
    says: Says,
    params: &[TypeParam],
    span: Span,
) -> rust::Abilities {
    let args = brackets(params.iter().map(|arg| layout::type_name(&arg.name)));
    let holds = brackets(params.iter().map(|arg| {
        let name = layout::type_name(&arg.name);
        if arg.can.key {
            format!("{name}: Eq + std::hash::Hash")
        } else {
            name
        }
    }));

    rust::Abilities {
        name,
        args,
        holds,
        generics: brackets(params.iter().map(|arg| bound(arg, false))),
        contracts: Vec::new(),
        equal_apart: Vec::new(),

        compared_as: Vec::new(),
        is_plain: false,
        is_error: false,
        says_equal: says.equal,
        equals_in_place: false,
        equal_bounds: None,
        place: None,
        says_hash: says.hash,
        says_less: says.less,
        says_at_most: says.at_most,
        says_text: says.text,
        says_repr: says.repr,
        says_in_place: false,
        is_kin: false,
        span,
    }
}
