//! Types that are left open, traits, and what has them.

use std::collections::BTreeSet;

use crate::check::methods_name;
use crate::lower::declarations::Lowerer;
use crate::lower::forms::{
    Abilities, Added, Contract, Expr, Function, Helper, Kinds, Stmt, StmtKind,
};
use crate::lower::names::{method_name, name, path, type_name};
use crate::lower::types::{any_name, handed_over, is_part, owned, read};
use crate::program::{self, is_public, Class, Program, Says};
use crate::source::Span;
use crate::types::{short, TypeParam};

impl Lowerer<'_> {
    /// `<T: Clone + PartialOrd>`, or nothing.
    pub fn generics(&mut self, open: &[TypeParam]) -> String {
        let all = open.iter().map(|one| {
            let mut bounds = if one.can.stays { vec![] } else { vec!["Clone".to_owned()] };
            let known = [
                (one.can.equal && !one.can.order && !one.can.key, "PartialEq"),
                (one.can.order, "PartialOrd"),
                (one.can.key, "Eq + std::hash::Hash + std::fmt::Debug"),
            ];
            bounds
                .extend(known.iter().filter(|(has, _)| *has).map(|(_, bound)| (*bound).to_owned()));

            if one.can.text {
                self.needs(if program::by_steps() { Helper::ShownShared } else { Helper::Shown });
                bounds.push("crn::Shown".to_owned());
            }
            bounds.extend(one.traits.iter().map(|one| trait_path(one)));
            format!("{}: {}", type_name(&one.name), bounds.join(" + "))
        });

        let all = all.collect::<Vec<String>>().join(", ");
        if all.is_empty() {
            return all;
        }
        format!("<{all}>")
    }

    /// A trait with what it asks for and gives.
    pub fn contract(&mut self, one: &program::Trait) -> Contract {
        let mut all = |methods: &[program::Function]| -> Vec<Function> {
            methods.iter().map(|method| self.method_of_trait(method, &one.name)).collect()
        };
        let (needed, methods) = (all(&one.needed), all(&one.methods));

        Contract {
            public: is_public(&one.name),
            name: type_name(&one.name),
            doc: one.doc.clone(),
            needed,
            methods,
            has_any: !one.has_self,
            span: one.span,
        }
    }

    /// Methods for a type that is not of this file.
    pub fn added(&mut self, one: &program::Added) -> Added {
        let methods = one.methods.iter().map(|method| self.method_of_trait(method, &one.key));
        Added {
            methods: methods.collect(),
            name: self.trait_for(&one.key, one.contract.as_deref()),
            is_own: one.contract.is_none(),
            of: if one.ty.views_self() { handed_over(&one.ty) } else { owned(&one.ty) },
            span: one.span,
        }
    }

    /// The name of the trait that methods with this key belong to.
    pub fn trait_for(&self, key: &str, contract: Option<&str>) -> String {
        contract.map_or_else(|| methods_name(key), type_name)
    }

    /// A method where a trait stands, which says itself who may call it.
    fn method_of_trait(&mut self, method: &program::Function, class: &str) -> Function {
        Function { public: false, is_spare: false, ..self.function(method, Some(class)) }
    }

    /// The methods that are for traits, and what the program says itself. Takes these methods away.
    pub fn abilities(
        &mut self,
        name: &str,
        generics: &[TypeParam],
        methods: &mut Vec<(Option<String>, Function)>,
        kept: &BTreeSet<String>,
        says: Says,
        span: Span,
    ) -> Abilities {
        let contracts = kept.iter().map(|of| {
            let (its, others) = std::mem::take(methods)
                .into_iter()
                .partition(|(contract, _)| contract.as_ref() == Some(of));
            *methods = others;
            let its = its.into_iter().map(|(_, one)| {
                let made = Function { public: false, is_spare: false, ..one.clone() };
                if !self.is_above(name, &one.name) {
                    return made;
                }

                // Two traits have it: this one, and that of the classes above.
                let body = through(&self.owner_name(name), &one);
                methods.push((None, one));
                Function { body, doc: None, written: String::new(), ..made }
            });
            (type_name(of), its.collect())
        });
        let contracts = contracts.collect();

        let args: Vec<String> = generics.iter().map(|one| type_name(&one.name)).collect();
        let held = generics.iter().map(|one| match one.can.key {
            true => format!("{}: Eq + std::hash::Hash", type_name(&one.name)),
            false => type_name(&one.name),
        });
        let held: Vec<String> = held.collect();
        let equal = methods.iter().map(|(_, method)| method).find(|m| m.name == "equals");

        Abilities {
            name: self.owner_name(name),
            generics: self.generics(generics),
            holds: match generics.iter().any(|one| one.can.key) {
                true => format!("<{}>", held.join(", ")),
                false if args.is_empty() => String::new(),
                false => format!("<{}>", args.join(", ")),
            },
            args: if args.is_empty() { String::new() } else { format!("<{}>", args.join(", ")) },
            contracts,
            span,

            is_plain: false,
            says_equal: says.equal,
            equal_apart: equal.map(|m| m.apart.clone()).unwrap_or_default(),
            is_error: self.is_error(name),
            says_hash: says.hash && generics.is_empty(),
            says_less: says.less && generics.is_empty(),
            says_at_most: says.at_most,
            says_text: says.text,
            says_repr: says.repr,
        }
    }

    /// Whether a class above `class` has a method with this name in Rust, for no trait of the program.
    fn is_above(&self, class: &str, method: &str) -> bool {
        self.above.get(class).is_some_and(|all| all.iter().any(|one| method_name(one) == method))
    }

    /// What every kind of a class can do, for the classes of which the program may say `any`.
    pub fn kinds(&mut self, program: &Program) -> Vec<Kinds> {
        let is_own_parent = |one: &&Class| {
            let has_sub =
                program.classes.iter().any(|other| other.parent.as_ref() == Some(&one.name.path));
            has_sub || program.any_classes.contains(&one.name.path)
        };
        let own = program.classes.iter().filter(is_own_parent).map(|one| (one, true));

        let is_far_parent = |one: &&Class| {
            is_public(short(&one.name))
                && program.classes.iter().any(|local| is_kind(program, local, &one.name))
        };
        let far = program.others.iter().filter(is_far_parent).map(|one| (one, false));

        own.chain(far).map(|(one, defines)| self.one_kinds(program, one, defines)).collect()
    }

    /// The `Any<Class>` trait (if `defines`) and `impl`s for local subclasses of `one`.
    fn one_kinds(&mut self, program: &Program, one: &Class, defines: bool) -> Kinds {
        let kinds = program.classes.iter().filter(|other| is_kind(program, other, &one.name));
        let kinds = kinds
            .map(|class| (crate::lower::names::handle_name(&class.name), class.span))
            .collect();
        let public = is_public(short(&one.name));

        let methods = one
            .methods
            .iter()
            .filter(|method| is_kind_method(method, public))
            .map(|method| self.method_of_trait(method, &one.name))
            .collect();

        let fields = one
            .fields
            .iter()
            .filter(|field| !public || is_public(&field.name) || type_is_public(&field.ty))
            .map(|field| {
                let is_plain = field.ty.is_plain();
                let ty = match field.boxed && !program::by_steps() {
                    true => format!("&Option<Box<{}>>", owned(field.ty.bare())),
                    false if is_plain || program::by_steps() => owned(&field.ty),
                    false if is_part(&field.ty) => read(&field.ty),
                    false => format!("&{}", owned(&field.ty)),
                };

                (name(&field.name), ty, is_plain)
            })
            .collect();

        Kinds {
            is_shared: program::by_steps() && !one.is_error,
            defines,
            public,
            name: any_name(&one.name, true),
            of: crate::lower::names::handle_name(&one.name),
            above: one.kept.iter().map(|of| type_name(of)).collect(),
            fields,
            methods,
            kinds,
            span: one.span,
        }
    }
}

/// Whether a method belongs on a class's `Any<Class>` trait.
fn is_kind_method(method: &program::Function, public: bool) -> bool {
    method.method_kind == program::MethodKind::Instance
        && !method.is_async
        && method.above_of.is_none()
        && method.contract.is_none()
        && method.generics.is_empty()
        && (!public
            || is_public(&method.name)
            || method.name.starts_with("__")
            || method_is_public(method))
}

/// Whether a method's parameter types, return type, and raised errors are all public.
fn method_is_public(method: &program::Function) -> bool {
    method.params.iter().all(|p| type_is_public(&p.ty))
        && type_is_public(&method.gives)
        && method.raises.iter().all(|e| is_public(short(e)))
}

/// Whether every named class, enum, distinct, or trait in `ty` is public.
fn type_is_public(ty: &crate::types::Type) -> bool {
    let mut public = true;
    ty.clone().mapped(&mut |one| {
        let names: Vec<&String> = match &one {
            crate::types::Type::Class(name, _) => vec![&name.path],
            crate::types::Type::Any(name, _) | crate::types::Type::Distinct(name, _) => vec![name],
            crate::types::Type::Enum(of) => vec![&of.name],
            crate::types::Type::Param(of) => of.traits.iter().collect(),
            _ => Vec::new(),
        };

        if names.into_iter().any(|name| !is_public(short(name))) {
            public = false;
        }
        one
    });
    public
}

/// The body of a method that calls the one of the type itself.
fn through(class: &str, one: &Function) -> Vec<Stmt> {
    let params = one.params.iter().map(|param| Expr::name(&param.name));
    let args = std::iter::once(Expr::name("self")).chain(params).collect();
    let function = format!("{class}::{}", one.name);
    vec![Stmt { kind: StmtKind::Last(Expr::Call { function, args }), span: one.span }]
}

/// Whether a class of a program is another one, or a kind of it.
fn is_kind(program: &Program, class: &Class, of: &str) -> bool {
    let mut here = Some(class);
    while let Some(one) = here {
        if one.name.path == of {
            return true;
        }
        let parent = one.parent.as_ref();
        here = parent.and_then(|name| {
            program.classes.iter().chain(&program.others).find(|class| class.name.path == *name)
        });
    }
    false
}

/// How Rust names a trait: one of a crate by its path.
fn trait_path(name: &str) -> String {
    match name.strip_prefix("::") {
        Some(of_crate) => of_crate.to_owned(),
        None => path(name, type_name),
    }
}
