//! Traits, and which types have them.

use crate::check::checker::{Checker, Head};
use crate::check::declarations::shaped::rewritten;
use crate::check::views::View;
use crate::diagnostics::{Diagnostic, Kind};
use crate::program::{Mode, Param, Trait};
use crate::source::Span;
use crate::syntax::tree::{self, Function, TypeName};
use crate::syntax::write_head;
use crate::types::builtins::ERRORS;
use crate::types::{short, Type, TypeParam};

/// What a trait asks for. The heads of its methods stand among those of all types, under its name.
#[derive(Clone, Debug, Default)]
pub struct Contract {
    /// The methods that a type has to bring along, as their first lines are written.
    pub needed: Vec<(String, String)>,
    /// Those that it has without saying so.
    pub given: Vec<String>,
    /// Whether a method takes or gives another value of the very type that has it.
    pub has_self: bool,
}

impl Contract {
    /// What the lines alone say, before any type is known.
    pub fn first(one: &tree::Trait) -> Self {
        let has_self = one.needed.iter().chain(&one.methods).any(|method| {
            let params = method.params.iter().map(|param| &param.ty);
            method.is_async || params.chain(&method.gives).any(names_self)
        });
        Self { has_self, ..Self::default() }
    }
}

/// Whether a type is written with `Self`.
fn names_self(written: &TypeName) -> bool {
    written.name.text == SELF || written.args.iter().any(names_self)
}

/// What stands for the type that has a trait, in the lines of the trait.
pub const SELF: &str = "Self";

impl Checker {
    /// Notes what a trait asks for and gives.
    pub fn contract(&mut self, one: &tree::Trait) {
        let name = one.name.text.clone();
        let me =
            TypeParam { name: SELF.to_owned(), traits: vec![name.clone()], ..Default::default() };
        let methods: Vec<Function> = one.needed.iter().chain(&one.methods).cloned().collect();

        self.with_open(&[me], |checker| checker.method_heads(&one.name, &[], &methods));
        for method in methods.iter().filter(|method| !method.generics.is_empty()) {
            let message = "a method of a trait leaves no type open so far";
            self.wrong(Kind::Type, method.name.span, message);
        }

        let written = |method: &Function| (method.name.text.clone(), write_head(method));
        let contract = Contract {
            needed: one.needed.iter().map(written).collect(),
            given: one.methods.iter().map(|method| method.name.text.clone()).collect(),
            ..Contract::first(one)
        };
        self.traits.insert(name, contract);
    }

    /// A trait with the lines of its methods.
    pub fn trait_with_lines(&mut self, one: &tree::Trait) -> Trait {
        self.only_calls_itself(one);
        let name = one.name.text.clone();
        let me =
            TypeParam { name: SELF.to_owned(), traits: vec![name.clone()], ..Default::default() };

        let methods = self.with_open(&[me], |checker| {
            let methods = checker.methods_of(&name, &one.methods);
            let needed = checker.methods_of(&name, &one.needed);
            (needed, methods)
        });
        let (needed, methods) = methods;
        let has_self = Contract::first(one).has_self;
        Trait { name, doc: one.doc.clone(), needed, methods, has_self, span: one.name.span }
    }

    /// Checks that the lines of a trait only call methods of `self`, where any type may have it.
    fn only_calls_itself(&mut self, one: &tree::Trait) {
        if Contract::first(one).has_self {
            return;
        }

        let (mut called, mut alone) = (Vec::new(), Vec::new());
        for method in &one.methods {
            rewritten(&mut method.body.clone(), &mut |value| match &value.kind {
                tree::ExprKind::Attribute { of, .. } => called.push(of.span),
                tree::ExprKind::Name(name) if name == "self" => alone.push(value.span),
                _ => {}
            });
        }

        for span in alone.into_iter().filter(|span| !called.contains(span)) {
            let message = "a trait only knows what its methods do, and not what `self` is";
            let write = format!("def f(it: any {}):", one.name.text);
            self.wrong_type(span, message.to_owned(), "write it in a function", write);
        }
    }

    /// Notes the traits that a type has, and checks that it has what they ask for.
    pub fn has_traits(&mut self, of: &tree::Name, bases: &[TypeName], methods: &[Function]) {
        for base in bases {
            if self.is_a_class(base) || self.rust_implementation(of, base, methods) {
                continue;
            }
            let Some(name) = self.trait_named(base) else {
                continue;
            };

            if name == "__crn_std::sqlite::SqlValue" {
                self.wrong(Kind::Type, base.name.span, "bind a scalar field, not the whole object");
                continue;
            }
            let kept = self.kept.entry(of.text.clone()).or_default();
            if !kept.insert(name.clone()) {
                continue;
            }

            let contract = self.traits[&name].clone();
            self.keeps_to(of, base, &name, &contract, methods);
        }

        self.methods_agree(of, methods);
    }

    /// A replacement method has the same signature as its original.
    fn methods_agree(&mut self, of: &tree::Name, methods: &[Function]) {
        if let Some(parent) = self.parents.get(&of.text).cloned() {
            for method in methods.iter().filter(|method| !method.is_copy) {
                let of_type = |of: &str| (of.to_owned(), method.name.text.clone());
                let above = self.methods.get(&of_type(&parent)).cloned();
                let own = self.methods.get(&of_type(&of.text)).cloned();

                if let (Some(above), Some(own)) = (above, own) {
                    if self.errors.contains(&of.text) && !is_of_a_value(method, &above) {
                        let message = format!(
                            "`{}` of an error cannot be done in another way below",
                            method.name.text
                        );
                        self.wrong(Kind::Type, method.name.span, message);
                    }

                    if !is_the_same(&above, &own, &Type::Broken) {
                        let message =
                            format!("`{}` has another `{}`", short(&parent), method.name.text);
                        let write = "take and give the same, or use another name".to_owned();
                        self.wrong(Kind::Type, method.name.span, format!("{message}: {write}"));
                    }
                }
            }
        }

        // What `implement` brings along has to be there in the trait.
        for method in methods.iter().filter(|method| !method.is_copy) {
            let Some(contract) = method.contract.as_ref().map(|one| self.full(&one.name.text))
            else {
                continue;
            };

            let key = (contract.clone(), method.name.text.clone());
            if self.traits.contains_key(&contract) && !self.methods.contains_key(&key) {
                let message = format!("`{}` asks for no `{}`", short(&contract), method.name.text);
                let write = format!("implement {}:", short(&of.text));
                self.wrong_type(method.name.span, message, "add it by itself", write);
            }
        }
    }

    /// Whether a type that a class is a kind of is a class, too.
    pub fn is_a_class(&self, base: &TypeName) -> bool {
        let is_known = base.name.text == "Exception" || ERRORS.contains(&base.name.text.as_str());
        is_known
            || self.python_error(&base.name.text).is_some()
            || self.classes.contains(&self.full(&base.name.text))
    }

    /// Checks that a type has every method of one trait as the trait says it.
    fn keeps_to(
        &mut self,
        of: &tree::Name,
        base: &TypeName,
        name: &str,
        contract: &Contract,
        methods: &[Function],
    ) {
        let mut missing = Vec::new();
        for (method, written) in &contract.needed {
            if !self.methods.contains_key(&(of.text.clone(), method.clone())) {
                missing.push(written.clone());
            }
        }

        if !missing.is_empty() {
            let message =
                format!("`{}` does not have all that `{}` asks for", short(&of.text), short(name));
            let span = if base.name.span == Span::default() { of.span } else { base.name.span };
            let wrong = Diagnostic::new(Kind::Type, span, message);
            let wrong = missing
                .into_iter()
                .fold(wrong, |wrong, one| wrong.or("it needs", format!("{one}:")));
            self.found.push(wrong);
        }

        for method in methods {
            let asked = self.methods.get(&(name.to_owned(), method.name.text.clone())).cloned();
            let own = self.methods.get(&(of.text.clone(), method.name.text.clone())).cloned();
            let (Some(asked), Some(own)) = (asked, own) else {
                continue;
            };

            let me = self.own_type(&of.text);
            if !is_the_same(&asked, &own, &me) {
                let message =
                    format!("`{}` is another one than that of `{}`", method.name.text, short(name));
                let needed = contract.needed.iter().find(|(one, _)| *one == method.name.text);
                let write = needed.map_or(String::new(), |(_, written)| format!("{written}:"));
                self.wrong_type(method.name.span, message, "write it like that", write);
            }
        }
    }

    /// Whether every value of a type has a trait of the program.
    pub fn has_trait(&self, ty: &Type, name: &str) -> bool {
        match ty {
            Type::Broken => true,
            Type::Param(one) if one.traits.iter().any(|one| one == name) => true,
            ty if name.starts_with("::") => self.has_rust_trait(ty, &name[2..]),
            Type::Param(_) => false,
            Type::Any(one) if one == name => true,
            ty => {
                let kept = self.key_of(ty).and_then(|key| self.kept.get(&key));
                kept.is_some_and(|kept| kept.contains(name))
            }
        }
    }
}

/// Whether an error in the place of one above it can be asked for a method: that waits for nothing, gives nothing that
/// it only looks at, and leaves no type open. Those of a trait or a sign belong to one class.
fn is_of_a_value(method: &Function, above: &Head) -> bool {
    let name = method.name.text.as_str();
    let is_simple = !above.is_async && above.view == View::None && above.generics.is_empty();
    let is_own = method.contract.is_none() && !matches!(above.gives, Type::Iterator(_));
    let is_sign = name.starts_with("__") && !["__str__", "__repr__"].contains(&name);
    is_simple && is_own && !is_sign
}

/// Whether two methods take and give the same, where one says `Self` for the type `me`.
pub fn is_the_same(asked: &Head, own: &Head, me: &Type) -> bool {
    let chosen = [(SELF.to_owned(), me.clone())].into();
    let is_like = |(one, other): (&Param, &Param)| {
        let same = one.mode == other.mode && one.passing == other.passing;
        same && one.name == other.name && one.ty.with(&chosen) == other.ty
    };

    let is_mutable = |head: &Head| head.receiver == Some(Mode::Mutable);
    // One that only looks at an object does where it might have changed it.
    let fits = is_mutable(asked) || !is_mutable(own);
    fits && asked.method_kind == own.method_kind
        && asked.params.len() == own.params.len()
        && asked.params.iter().zip(&own.params).all(is_like)
        && asked.is_async == own.is_async
        && asked.gives.with(&chosen) == own.gives
        && asked.view == own.view
        && asked.gives_own == own.gives_own
        && asked.raises == own.raises
}
