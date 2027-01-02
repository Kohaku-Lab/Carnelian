//! Passing the original to a crate, directly or through another function.

use std::collections::{BTreeMap, BTreeSet};

use crate::check::checker::{Checker, Head};
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind, Mode, Program, Role, RustCall};
use crate::source::Span;
use crate::stdlib::ROOT;
use crate::syntax::tree::{Item, Module};
use crate::types::{short, Foreign, Type};

impl Checker {
    /// A direct crate value uses its own Clone implementation, including for shared handles.
    pub fn check_clone(&mut self, ty: &Type, span: Span) {
        let Type::Rust(one) = ty else { return self.copies_deeply(ty, span) };
        // This module requests copy support even if the call uses the crate's own implementation.
        self.copied_types.entry(self.at.clone()).or_default();
        if !one.is_clone && !one.is_copy {
            let why = format!("`clone` cannot copy `{ty}`: it does not implement Rust's `Clone`; use the original or make another value");
            self.wrong(Kind::Type, span, why);
        }
    }

    /// A compound value has to copy its contents, not just clone their handles.
    pub fn check_apart(&mut self, ty: &Type, span: Span) {
        let Some(part) = self.without_apart(ty) else { return };
        if let Type::Class(name, _) = part {
            let (message, name) = (format!("a `{part}` cannot be copied"), short(name));
            return self.wrong_type(span, message, "make a new one there", format!("{name}(...)"));
        }

        let why = if part.atomic_state() {
            format!("`clone` cannot make independent atomic values in `{ty}`; `{part}` has no deep copy")
        } else {
            format!("`clone` needs a deep copy of `{part}` in `{ty}`; this crate type does not provide `Apart`")
        };
        self.wrong(Kind::Type, span, why);
    }

    /// Follow stored values and generic copy bounds, but not callback signatures or opaque type arguments.
    pub fn without_apart<'a>(&self, ty: &'a Type) -> Option<&'a Type> {
        match ty {
            Type::Rust(one) => match self.apart_parts(one) {
                Some(parts) => parts.iter().find_map(|part| self.without_apart(part)),
                None if self.has_rust_trait(ty, "carnelian_std::Apart") => None,
                None => Some(ty),
            },

            Type::Own(t) | Type::Maybe(t) | Type::List(t) | Type::Set(t) | Type::Distinct(_, t) => {
                self.without_apart(t)
            }
            Type::Dict(k, v) => self.without_apart(k).or_else(|| self.without_apart(v)),
            Type::Class(name, _) if self.keeps_one(name, &mut BTreeSet::new()) => Some(ty),
            Type::Tuple(parts) | Type::Class(_, parts) => {
                parts.iter().find_map(|p| self.without_apart(p))
            }
            _ => None,
        }
    }

    /// Whether a class of the standard library has something that cannot be copied, which only its own file says. A
    /// class of the program says so at its field.
    fn keeps_one(&self, name: &str, seen: &mut BTreeSet<String>) -> bool {
        if !name.starts_with(ROOT) || !seen.insert(name.to_owned()) {
            return false;
        }

        let fields = self.heads.get(name).into_iter().flat_map(|head| &head.params);
        fields.into_iter().any(|field| {
            field.ty.has(&|part| match part {
                Type::Function(one) => !one.is_copied(),
                Type::Iterator(_) => true,
                Type::Rust(_) => self.without_apart(part).is_some(),
                Type::Class(name, _) => self.keeps_one(name, &mut seen.clone()),
                _ => false,
            })
        })
    }

    /// Inputs to the library's Apart implementations, for both bounds and class dependencies.
    pub fn apart_parts<'a>(&self, one: &'a Foreign) -> Option<&'a [Type]> {
        let args = one.args.as_slice();
        match (one.path.as_str(), args) {
            ("std::string::String", []) => Some(args),
            ("std::vec::Vec" | "std::option::Option" | "std::boxed::Box", [_]) => Some(args),
            ("std::rc::Rc", [Type::Rust(cell)])
                if cell.path == "std::cell::RefCell" && cell.args.len() == 1 =>
            {
                Some(&cell.args)
            }

            ("std::collections::HashMap", [key, _]) => {
                let hashes = self.has_rust_trait(key, "std::hash::Hash");
                (hashes && self.has_rust_trait(key, "std::cmp::Eq")).then_some(args)
            }
            _ => None,
        }
    }

    /// A value that has no copy is gone after the call that takes it.
    pub fn hands_on(&mut self, value: &Expr, end: usize) {
        if let Some(name) = self.never_copied(&value.ty) {
            self.require_transfer(value, end, &name);
        }
    }

    /// Checks the concrete arguments and receiver whose data leave their handles.
    pub(super) fn check_transfers(&mut self, call: &RustCall, end: usize) {
        for (at, input) in call.of.iter().chain(&call.args).enumerate() {
            let object = call.consumes_object(at, input);
            let taken = matches!(input.kind, ExprKind::Own(_) | ExprKind::Give(_));
            if !(object || taken && self.never_copied(&input.ty).is_some()) {
                continue;
            }
            let value = original(input);
            if object && value.is_place() {
                self.require_transfer(value, end, &value.ty.to_string());
            }
            self.needs_original(value, call.written());
        }
    }

    /// Only a whole, ordinary parameter can also ask its caller for the original.
    fn needs_original(&mut self, value: &Expr, cause: &str) {
        let value = match &value.kind {
            ExprKind::Known(inner) => inner.as_ref(),
            _ => value,
        };
        let ExprKind::Local(root) = value.kind else { return };
        let var = &self.vars[root];
        let eligible = var.role == Role::Param(Mode::Read) && !var.is_view;
        if eligible && matches!(var.ty.bare(), Type::Rust(one) if !one.is_copy) {
            self.needed_whole.entry(var.site).or_insert_with(|| cause.to_owned());
        }
    }

    /// A call elsewhere needs the same value as the final crate call, even for a type with `Clone`.
    pub fn forwarded_original(&mut self, input: &Expr, before: usize, cause: &str) {
        let value = original(input);
        self.needs_original(value, cause);
        if self.never_copied(&value.ty).is_none() {
            self.require_transfer(value, input.span.end, &value.ty.to_string());
        }
        for wrong in &mut self.found[before..] {
            if wrong.span == value.span && wrong.kind == Kind::Type {
                wrong.message.push_str(&format!("; `{cause}` needs the original"));
            }
        }
    }

    /// Refine the same signatures used to check callers, export names and generate Rust.
    pub fn transfer_heads(&mut self, module: &Module, heads: &mut [Option<Head>]) -> bool {
        if self.needed_whole.is_empty() {
            return false;
        }
        let mut changed = false;

        for (item, head) in module.items.iter().zip(heads) {
            let (Item::Function(one), Some(head)) = (item, head) else { continue };
            if one.exported.is_some() || !one.decorators.is_empty() {
                continue;
            }
            if refine(head, &self.needed_whole) {
                self.heads.insert(one.name.text.clone(), head.clone());
                changed = true;
            }
        }

        for ((owner, name), head) in &mut self.methods {
            if self.declared.contains(owner)
                && !self.parents.contains_key(owner)
                && !self.parents.values().any(|parent| parent == owner)
                && !self.kept.contains_key(owner)
                && name != "__init__"
                && head.rust_contract.is_none()
            {
                changed |= refine(head, &self.needed_whole);
            }
        }
        changed
    }

    /// Record the contract of local and imported calls, with the receiver counted as input zero.
    pub fn note_originals(&self, program: &mut Program) {
        for (name, head) in &self.heads {
            if !head.taken_by.is_empty() {
                program.originals.insert(name.clone(), head.taken_by.clone());
            }
        }
        for ((owner, name), head) in &self.methods {
            if !head.taken_by.is_empty() {
                let first = usize::from(head.receiver.is_some());
                let args = head.taken_by.iter().map(|(at, why)| (at + first, why.clone()));
                program.originals.insert(format!("{owner}.{name}"), args.collect());
            }
        }
    }

    /// The name of a type whose values nobody can copy, or nothing for others.
    pub fn never_copied(&self, ty: &Type) -> Option<String> {
        match ty.bare() {
            Type::Rust(one) if !one.is_clone => Some(one.name().to_owned()),
            Type::Param(one) if one.can.stays => Some(one.name.clone()),
            _ => None,
        }
    }
}

/// The place supplied by the caller before adapting it to the parameter type.
fn original(mut value: &Expr) -> &Expr {
    while let ExprKind::Give(inner) | ExprKind::Own(inner) | ExprKind::Some(inner) = &value.kind {
        value = inner;
    }
    value
}

/// A parameter changes direction at most once, including in a recursive group.
fn refine(head: &mut Head, needed: &BTreeMap<usize, String>) -> bool {
    let mut changed = false;
    for (at, param) in head.params.iter_mut().enumerate() {
        let Some(cause) = param.span.and_then(|span| needed.get(&span.start)) else { continue };
        if param.mode == Mode::Read && !param.is_view && param.default.is_none() {
            param.mode = Mode::Take;
            head.taken_by.insert(at, cause.clone());
            changed = true;
        }
    }
    changed
}
