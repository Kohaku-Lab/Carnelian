//! What a call of something from a crate means.

use crate::check::checker::Checker;
use crate::check::crates::projections::inherent;
use crate::check::crates::Taken;
use crate::diagnostics::Kind;
use crate::imports::{Callable, Receiver, Shape, Signature};
use crate::program::{Expr, ExprKind, RustName};
use crate::syntax::tree;
use crate::types::{Chosen, Foreign, Type};

/// The function that makes a value of a type, as nearly every crate calls it.
const NEW: &str = "new";

/// How a program writes a call.
#[derive(Clone, Copy)]
pub struct Written<'a> {
    pub args: &'a [tree::Arg],
    /// The types in brackets behind the name.
    pub brackets: Option<&'a tree::Expr>,
    /// The type that the result has to have.
    pub wanted: Option<&'a Type>,
    pub call: &'a tree::Expr,
}

/// A function of a crate at the place where it is called.
pub struct Called<'a> {
    pub path: RustName,
    /// How a message names it.
    pub name: &'a str,
    /// What a method is called on.
    pub of: Option<Expr>,
    /// What the open types of the type around it are.
    pub known: Chosen,
}

impl Checker {
    /// `name(args)`, where `name` means something from a crate.
    pub fn call_taken(&mut self, name: &str, taken: &Taken, written: Written) -> (ExprKind, Type) {
        let path = match taken {
            Taken::Function(path, signature) => {
                let path = RustName::Path(path.clone());
                let called = Called { path, name, of: None, known: Chosen::new() };
                return self.call_rust(called, signature, written);
            }

            Taken::Derive(_) | Taken::Trait(_) => {
                let message = format!("`{name}` says what a type can do, and cannot be called");
                self.wrong(Kind::Type, written.call.span, message);
                return self.not_called(written.args);
            }
            Taken::Missing => return self.not_called(written.args),
            Taken::Type(path) => path,
        };

        if let Some(result) = self.construct(path, name, written) {
            return result;
        }

        let functions = self.type_at(path).map(|one| &one.functions);
        let new = functions.and_then(|all| all.get(NEW)).cloned();
        let takes = new.as_ref().and_then(|one| one.as_ref().ok()).map(|one| one.params.len());
        if let ([_], None | Some(0)) = (written.args, takes) {
            if let Some(source) = self.made_from(path) {
                let signature = Ok(from(path, source));
                return self.call_function(path, name, "from", &signature, written);
            }
        }

        let Some(signature) = new else {
            let message = format!("a `{name}` is not made like this; the crate gives one");
            self.wrong(Kind::Type, written.call.span, message);
            return self.not_called(written.args);
        };
        self.call_function(path, name, NEW, &signature, written)
    }

    /// `of.name(args)`, where `of` is the type of a crate with this path.
    pub fn call_of_type(
        &mut self,
        path: &str,
        name: &tree::Name,
        written: Written,
    ) -> (ExprKind, Type) {
        if self.rust_variant(path, &name.text) {
            return self.variant(path, name, Some(written.args), written.call);
        }

        let Some(signature) = self.type_at(path).and_then(|one| one.functions.get(&name.text))
        else {
            self.no_function_of(path, name, &[]);
            return self.not_called(written.args);
        };

        let signature = signature.clone();
        if signature.as_ref().is_ok_and(Signature::is_method) {
            let message = format!("`{}` is called on a value, and this is a type", name.text);
            let write = format!("x.{}(...)", name.text);
            self.wrong_type(name.span, message, "how it is written", write);
            return self.not_called(written.args);
        }
        self.call_function(path, &name.text, &name.text, &signature, written)
    }

    /// The function `own` of the type at `path`, which a message calls `name`.
    fn call_function(
        &mut self,
        path: &str,
        name: &str,
        own: &str,
        signature: &Callable,
        written: Written,
    ) -> (ExprKind, Type) {
        let path = RustName::OfType(path.to_owned(), None, own.to_owned());
        self.call_rust(Called { path, name, of: None, known: Chosen::new() }, signature, written)
    }

    /// A derived trait's associated function, such as `Args.parse()`.
    pub fn rust_associated(
        &mut self,
        owner: &str,
        name: &str,
        written: Written,
    ) -> Option<(ExprKind, Type)> {
        let paths = self.derived_traits.get(owner)?.iter().cloned().collect();
        let (path, signature) = self.of_a_trait(paths, name)?;
        if signature.as_ref().is_ok_and(Signature::is_method) {
            return None;
        }

        let ty = self.own_type(owner);
        let known = Chosen::from([("Self".to_owned(), ty.clone())]);
        let path = RustName::Associated(ty, path, name.to_owned());
        Some(self.call_rust(Called { path, name, of: None, known }, &signature, written))
    }

    /// A default method supplied by a Rust trait on a class of this program.
    pub fn rust_default(
        &mut self,
        of: &Expr,
        name: &str,
        how: Written,
    ) -> Option<(ExprKind, Type)> {
        let traits = self.kept.get(of.ty.key()?)?;
        let paths = traits.iter().filter_map(|path| path.strip_prefix("::").map(str::to_owned));
        let (path, signature) = self.of_a_trait(paths.collect(), name)?;
        let known = Chosen::from([("Self".to_owned(), of.ty.clone())]);
        let path = RustName::OfTrait(path, name.to_owned());
        Some(self.call_rust(Called { path, name, of: Some(of.clone()), known }, &signature, how))
    }

    /// `of.name(args)`, where `of` is a value of a crate.
    pub fn call_on_rust(
        &mut self,
        mut of: Expr,
        name: &tree::Name,
        written: Written,
    ) -> (ExprKind, Type) {
        let ty = match of.ty.clone() {
            Type::Rust(ty) => ty,
            Type::Param(_) => return self.call_by_trait(of, name, written),
            ty if ty.key().is_some() => Box::new(Foreign {
                path: ty.key().unwrap_or_default().to_owned(),
                ..Foreign::default()
            }),
            _ => return self.not_called(written.args),
        };

        let Some((path, signature, known, borrow)) = self.lookup_method(&of.ty, &ty, &name.text)
        else {
            return self.missing_method(&of.ty, &ty, name);
        };
        if borrow {
            Self::borrow_receiver(&mut of);
        }

        if signature.as_ref().is_ok_and(|one| !one.is_method()) {
            let message = format!("`{}` is called on the type, and this is a value", name.text);
            let write = format!("{}.{}(...)", ty.name(), name.text);
            self.wrong_type(name.span, message, "how it is written", write);
            return self.not_called(written.args);
        }
        self.call_rust(Called { path, name: &name.text, of: Some(of), known }, &signature, written)
    }

    /// Keeps a borrowed path when the next method takes `&Path`, not its owned `PathBuf`.
    fn borrow_receiver(of: &mut Expr) {
        let ExprKind::Rust(call) = &mut of.kind else { return };
        if !call.raises && call.gives == Shape::Path {
            let path = "std::path::Path".to_owned();
            call.gives = Shape::TypeRef(path.clone(), Vec::new());
            let lent = crate::types::Foreign { path, borrows: true, ..Default::default() };
            of.ty = Type::Rust(Box::new(lent));
        }
    }

    /// `of.name(args)`, where `of` is of an open type that has traits of crates.
    fn call_by_trait(&mut self, of: Expr, name: &tree::Name, written: Written) -> (ExprKind, Type) {
        let Some((of_trait, signature)) = self.of_a_trait(traits_said(&of.ty), &name.text) else {
            self.no_attribute(&of, name);
            return self.not_called(written.args);
        };
        let known = Chosen::from([("Self".to_owned(), of.ty.clone())]);
        let path = RustName::OfTrait(of_trait, name.text.clone());
        self.call_rust(Called { path, name: &name.text, of: Some(of), known }, &signature, written)
    }

    /// A method of what a value stands for, with what the open types of that are. It only looks at the value.
    fn of_another(&self, ty: &Type, name: &str) -> Option<(RustName, Chosen, Callable)> {
        let other = self.stands_for_type(ty)?;
        let one = self.type_at(&other.path)?;
        let signature = one.functions.get(name)?;

        let known = one.open.iter().cloned().zip(other.args.iter().cloned()).collect();
        let is_look = signature.as_ref().map_or(true, |one| one.receiver == Some(Receiver::Looks));
        let path = if other.path.starts_with("std::sync::atomic::Atomic") {
            RustName::OfType(other.path, None, name.to_owned())
        } else {
            RustName::Method(name.to_owned())
        };
        is_look.then(|| (path, known, signature.clone()))
    }

    /// A method that a type has by a trait, with the path of that. One that can be called comes first.
    pub(super) fn of_a_trait(&self, traits: Vec<String>, name: &str) -> Option<(String, Callable)> {
        let found = traits.into_iter().filter_map(|of| {
            let one = self.trait_at(&of)?.get(name)?.clone();
            Some((of, one))
        });

        let mut found: Vec<(String, Callable)> = found.collect();
        found.sort_by_key(|(_, one)| one.is_err());
        found.into_iter().next()
    }

    /// The callable selected by Rust method lookup without issuing a diagnostic.
    fn lookup_method(
        &self,
        of: &Type,
        ty: &Foreign,
        name: &str,
    ) -> Option<(RustName, Callable, Chosen, bool)> {
        if let Some(one) = self.type_at(&ty.path) {
            if let Some(signature) = inherent(one, ty, name) {
                let known = one.open.iter().cloned().zip(ty.args.iter().cloned()).collect();
                return Some((RustName::Method(name.to_owned()), signature, known, false));
            }
        }

        if let Some((owner, signature)) = self.imported_method(of, ty, name) {
            let known = Chosen::from([("Self".to_owned(), of.clone())]);
            return Some((RustName::OfTrait(owner, name.to_owned()), signature, known, false));
        }
        let (path, known, signature) = self.of_another(of, name)?;
        Some((path, signature, known, true))
    }

    /// A zero-argument length method callable on this particular Rust value.
    pub fn has_length_method(&self, of: &Type) -> bool {
        let Type::Rust(ty) = of else { return false };
        let Some((_, Ok(one), ..)) = self.lookup_method(of, ty, "len") else { return false };
        one.receiver == Some(Receiver::Looks)
            && one.params.is_empty()
            && !one.is_async
            && one.raises.is_none()
            && matches!(one.gives, Shape::Int(_))
    }

    /// Whether the type of a crate has a method with this name, by itself or by a trait.
    pub fn has_rust_method(&self, ty: &Foreign, name: &str) -> bool {
        self.lookup_method(&Type::Rust(Box::new(ty.clone())), ty, name).is_some()
    }

    /// Says that a type has no function with this name.
    pub(super) fn no_function_of(&mut self, path: &str, name: &tree::Name, traits: &[String]) {
        let own = self.type_at(path).into_iter().flat_map(|one| one.functions.keys());
        let ty = self.rust_type(path, Vec::new());
        let other = ty.and_then(|ty| self.stands_for_type(&ty));
        let other = other.as_ref().and_then(|one| self.type_at(&one.path));
        let own = own.chain(other.into_iter().flat_map(|one| one.functions.keys()));
        let by_trait = traits.iter().filter_map(|of| self.trait_at(of)).flat_map(|all| all.keys());

        let known: Vec<String> = own.chain(by_trait).cloned().collect();
        let of = path.rsplit("::").next().unwrap_or(path);
        let message = format!("{of} has no `{}`", name.text);
        self.unknown(name.span, message, &name.text, known.iter().map(String::as_str));
    }
}

/// The traits of crates that the program asks for an open type to have.
pub fn traits_said(ty: &Type) -> Vec<String> {
    let Type::Param(one) = ty else { return Vec::new() };
    one.traits.iter().filter_map(|of| of.strip_prefix("::")).map(str::to_owned).collect()
}

/// What `From` takes and gives, for the type at `path`.
fn from(path: &str, source: Shape) -> Signature {
    let gives = Shape::Type(path.to_owned(), Vec::new());
    Signature { params: vec![("value".to_owned(), source)], ..Signature::direct(None, gives) }
}
