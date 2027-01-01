//! `[T, U: Ordered and Key]` behind the name of a function or a class.

use std::collections::HashSet;

use crate::check::checker::Checker;
use crate::check::declarations::params::borrowed_when_plain;
use crate::diagnostics::Kind;
use crate::source::Span;
use crate::syntax::tree::{self, Generic, TypeForm, TypeName};
use crate::types::builtins::other_python_error;
use crate::types::{Can, Signature, Taken, Type, TypeParam};

impl Checker {
    /// The types in brackets, with what each of them can do.
    pub fn type_params(&mut self, written: &[Generic]) -> Vec<TypeParam> {
        let mut names = HashSet::new();
        let mut params = Vec::new();

        for one in written {
            let name = &one.name;
            if !names.insert(&name.text) || self.open.contains_key(&name.text) {
                let message = format!("there is another `{}` already", name.text);
                self.wrong(Kind::Name, name.span, message);
            }
            self.free_for_a_type(name);

            let (mut can, mut traits) = (Can::default(), Vec::new());
            for bound in &one.bounds {
                if can.learn(&bound.name.text) {
                    continue;
                }
                match self.taken_trait(&bound.name.text) {
                    // One of a crate is known by its path.
                    Some(path) => traits.push(format!("::{path}")),
                    None => traits.extend(self.trait_named(bound)),
                }
            }

            params.push(TypeParam { name: name.text.clone(), can, traits });
        }
        params
    }

    /// Reads something in which these types have their names.
    pub fn with_open<T>(&mut self, params: &[TypeParam], inside: impl FnOnce(&mut Self) -> T) -> T {
        let before = self.open.clone();
        self.open.extend(params.iter().map(|one| (one.name.clone(), one.clone())));

        let made = inside(self);
        self.open = before;
        made
    }

    /// The full name of the trait that a bound names. When there is none, that is said.
    pub fn trait_named(&mut self, written: &TypeName) -> Option<String> {
        let name = &written.name;
        let full = self.full(&name.text);
        if self.traits.contains_key(&full) && matches!(written.form, TypeForm::Named) {
            return Some(full);
        }

        if self.classes.contains(&full) || self.enums.contains_key(&full) {
            let message = format!(
                "class bounds like `[T: {}]` are not supported yet; only trait bounds work so far",
                name.text
            );
            let write = format!("trait {}:", name.text);
            self.wrong_type(name.span, message, "say what a type has to do", write);
            return None;
        }

        if self.missing_import(&name.text) {
            return None;
        }
        if let Some(why) = other_python_error(&name.text) {
            let message = format!("`{}` cannot stand above an error of your own: {why}", name.text);
            let write = "(Exception)".to_owned();
            self.wrong_type(name.span, message, "make it an error by itself", write);
            return None;
        }

        let own = self.traits.keys().filter(|name| !name.contains("::")).cloned();
        let near = self.near.iter().filter(|(_, full)| self.traits.contains_key(*full));
        let known: Vec<String> = own.chain(near.map(|(name, _)| name.clone())).collect();
        let known = known.iter().map(String::as_str).chain(Can::NAMES);
        let message = format!("there is no trait `{}`", name.text);
        self.unknown(name.span, message, &name.text, known);
        None
    }

    /// `(int, str) -> bool`.
    pub fn function_type(
        &mut self,
        written: &TypeName,
        gives: Option<&TypeName>,
        raises: Vec<String>,
    ) -> Type {
        let tree::TypeForm::Function { mutable, .. } = &written.form else { unreachable!() };
        let takes = written.args.iter().zip(mutable).map(|(one, &mutable)| {
            let ty = self.type_of(one);
            if mutable {
                self.mutable_input(&ty, one.name.span);
            }
            let is_open = borrowed_when_plain(&ty);
            Taken { ty, is_open, is_own: false, mutable }
        });
        let takes: Vec<Taken> = takes.collect();

        let yields = gives.is_some_and(TypeName::yields);
        let mut gives = gives.map_or(Type::None, |one| self.type_of(one));
        let mut raises = raises;
        if let (true, Type::Iterator(iter)) = (yields, &mut gives) {
            iter.failure = self.callback_failure(&raises, written.name.span);
            iter.raises = std::mem::take(&mut raises);
        }

        if takes.iter().any(|one| one.is_open && matches!(one.ty, Type::Maybe(_))) {
            let message = "such a function takes nothing that may be None so far";
            self.wrong(Kind::Type, written.name.span, message);
            return Type::Broken;
        }
        if takes.iter().any(|one| holds_a_function(&one.ty)) || holds_a_function(&gives) {
            let message = "a function that is a value takes and gives no other one so far";
            self.wrong(Kind::Type, written.name.span, message);
            return Type::Broken;
        }
        let failure = self.callback_failure(&raises, written.name.span);
        Type::Function(Box::new(Signature { takes, gives, raises, failure }))
    }

    /// Checks a stored callback's signature before it leaves its scope.
    pub fn can_leave(&mut self, ty: &Type, span: Span) {
        if !holds_a_function(ty) {
            return;
        }
        if ty.has(&|one| matches!(one, Type::Param(_) | Type::Any(..) | Type::Rust(_))) {
            let message = "a stored function needs concrete types of the program".to_owned();
            self.wrong_type(span, message, "write a concrete signature", "(int) -> int".to_owned());
        }
    }
}

/// Whether a function is in such a value.
fn holds_a_function(ty: &Type) -> bool {
    // A crate says itself how long it keeps one.
    !matches!(ty, Type::Rust(_)) && ty.has(&|one| matches!(one, Type::Function(_)))
}

/// Whether a function only looks at its values of the type `name`, or changes them where they are.
pub fn is_only_lent(function: &tree::Function, name: &str) -> bool {
    let is_kept = |one: &tree::Param| {
        let is_whole = one.ty.name.text == name && one.ty.args.is_empty() && !one.ty.or_none;
        says(&one.ty, name) && (!is_whole || one.ty.is_own)
    };
    let gives = function.gives.as_ref().is_some_and(|gives| says(gives, name));
    !gives && !function.params.iter().any(is_kept)
}

/// Whether a type is written with this name in it.
fn says(ty: &tree::TypeName, name: &str) -> bool {
    let gives = match &ty.form {
        tree::TypeForm::Function { gives: Some(gives), .. } => says(gives, name),
        _ => false,
    };
    gives || ty.name.text == name || ty.args.iter().any(|one| says(one, name))
}
