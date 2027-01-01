//! The text of a value, and the declarations it needs in this file.

use std::collections::BTreeSet;

use crate::form::nicer::Nicer;
use crate::form::rust::{Expr, Helper};
use crate::program::Program;
use crate::types::{in_file, is_of_project, Size, Type};

/// The values passed here are already evaluated, and held as for a look at each one.
pub struct Words<'a> {
    pub(super) program: &'a Program,
    helpers: &'a mut BTreeSet<Helper>,
    /// Where a conversion or a comparison can stop.
    pub line: Expr,
    /// Classes, enums and distinct types whose Rust declarations need `Repr`.
    pub shown_types: BTreeSet<String>,
}

impl<'a> Words<'a> {
    /// The words of one file and the helpers they use.
    pub fn new(program: &'a Program, helpers: &'a mut BTreeSet<Helper>) -> Self {
        Self { program, helpers, line: Expr::Line(None), shown_types: BTreeSet::new() }
    }

    /// A call to a helper of this file.
    pub(super) fn help(&mut self, helper: Helper, args: Vec<Expr>) -> Expr {
        self.need(helper);
        Expr::Help { helper, args }
    }

    /// The helper and those that it calls, each once.
    pub(in crate::form) fn need(&mut self, helper: Helper) {
        if helper == Helper::ReprShared && self.helpers.contains(&Helper::ReprRound) {
            return;
        }
        if self.helpers.insert(helper) {
            for &other in helper.needs() {
                self.need(other);
            }
        }
    }

    /// `str`: the result is a String, including when the input was borrowed.
    pub fn shown(&mut self, ty: &Type, value: Expr) -> Expr {
        match ty.held() {
            Type::Float | Type::Sized(Size::F64) => self.help(Helper::FloatText, vec![value]),
            Type::Sized(Size::F32) => self.help(Helper::FloatText, vec![value.cast("f64")]),
            Type::Bool => self.help(Helper::BoolText, vec![value]).to_text(),
            Type::Int | Type::BigInt | Type::Sized(_) | Type::Distinct(..) | Type::Str
                if Nicer::chosen().texts =>
            {
                value.said()
            }
            Type::Int | Type::BigInt | Type::Sized(_) | Type::Distinct(..) | Type::Str => {
                value.method("to_string", vec![])
            }

            // What these say may be a function of a program, which runs before anything is written.
            Type::Rust(_) => value.method("to_string", vec![]),
            Type::Class(id, _) if id.is_error => value.method("to_string", vec![]),

            Type::Maybe(inner) if **inner == Type::Str => or_none(value).to_text(),
            ty if matches!(ty.bare(), Type::Param(_)) => self.open_text(reference(ty, value)),
            ty if ty.bare().union().is_some() => {
                self.describe(ty);
                if ty.bare().union().is_some_and(|one| one.members.contains(&Type::BigInt)) {
                    self.need(Helper::ShownBigInt);
                }
                self.open_text(reference(ty, value))
            }
            _ => self.repr(ty, value),
        }
    }

    /// A value whose concrete type is known at its caller.
    fn open_text(&mut self, value: Expr) -> Expr {
        self.need(Helper::Shown);
        Expr::call("crn::Shown::shown", value)
    }

    /// Includes types shown on the other side of a call, even if they do not occur in this body.
    pub fn declarations(&mut self) {
        let program = self.program;
        for (_, ty) in &program.shown_args {
            self.need(Helper::Shown);
            self.describe(ty);
            if matches!(ty.bare(), Type::List(_)) {
                self.need(Helper::ShownShared);
            }
            if ty.bare() == &Type::BigInt {
                self.need(Helper::ShownBigInt);
            }
        }

        for error in program.classes.iter().filter(|one| one.is_error) {
            let is_message = matches!(&error.fields[..], [one] if one.name == "message");
            let is_named = program.needs.says_errors && error.says.named;
            if is_named || !error.says.text && !is_message {
                for field in &error.fields {
                    if !field.ty.widened().is_number() {
                        self.need(Helper::Repr);
                        self.describe(&field.ty);
                    }
                }
            }
        }

        // Other files call the defining module's reader. Local uses ask for their own adapters.
        for name in program.shown.iter().filter(|name| !in_file(name)) {
            self.named(name, false);
        }
    }

    /// What the implementation of `Repr` for this type calls.
    pub fn describe(&mut self, ty: &Type) {
        match ty {
            Type::Int | Type::Sized(Size::I64) => self.need(Helper::ReprInt),
            Type::BigInt => self.need(Helper::ReprBigInt),
            Type::Float | Type::Sized(Size::F64) => self.need(Helper::ReprFloat),
            Type::Sized(Size::F32) => self.need(Helper::ReprFloat32),
            Type::Sized(_) => self.need(Helper::ReprSized),
            Type::Bool => self.need(Helper::ReprBool),
            Type::Bytes => self.need(Helper::ReprBytes),
            Type::Str => self.need(Helper::ReprStr),
            Type::None => self.need(Helper::ReprNone),

            Type::Maybe(item) => {
                self.need(Helper::ReprOption);
                self.describe(item);
            }
            Type::Tuple(parts) => {
                self.need(Helper::ReprTuple);
                parts.iter().for_each(|part| self.describe(part));
            }
            Type::List(_) | Type::Set(_) | Type::Dict(..) => self.collection(ty),
            Type::Own(inner) => self.describe(inner),

            Type::Class(id, args) => {
                args.iter().for_each(|arg| self.describe(arg));
                self.named(&id.path, !args.is_empty());
            }
            Type::Enum(one) => {
                one.members.iter().for_each(|part| self.describe(part));
                self.named(&one.name, false);
            }
            Type::Distinct(name, base) => {
                self.named(name, false);
                self.describe(base);
            }

            Type::Param(_) => self.need(Helper::Shown),
            Type::Iterator(_)
            | Type::Function(_)
            | Type::Any(..)
            | Type::Rust(_)
            | Type::Broken => (),
        }
    }

    /// The outer container and every key and item.
    fn collection(&mut self, ty: &Type) {
        self.need(Helper::ReprShared);
        match ty {
            Type::List(item) => {
                self.need(Helper::ReprList);
                self.describe(item);
            }
            Type::Set(item) => {
                self.need(Helper::ReprSet);
                self.describe(item);
            }

            Type::Dict(key, item) => {
                self.need(Helper::ReprDict);
                self.describe(key);
                self.describe(item);
            }
            _ => (),
        }
    }

    /// Follows fields unless the type itself supplies the text, stopping at a recursive edge.
    fn named(&mut self, name: &str, open: bool) {
        self.need(Helper::Repr);
        if !self.shown_types.insert(name.to_owned()) {
            return;
        }

        let p = self.program;
        // A closed imported class writes its own fields. Enum payloads are written in this file.
        let others = p.others.iter().filter(|_| open || is_of_project(name));
        let classes = p.classes.iter().chain(others);
        if let Some(class) = classes.filter(|c| !c.says.repr).find(|c| c.name.path == name) {
            for field in &class.fields {
                self.describe(&field.ty);
            }
        }

        let enums = p.enums.iter().chain(&p.other_enums);
        if let Some(one) = enums.filter(|e| !e.says.repr).find(|e| e.name == name) {
            for part in one.variants.iter().flat_map(|variant| &variant.parts) {
                self.describe(&part.ty);
            }
        }
    }
}

/// Small values arrive by value. Everything else is already a reference.
pub(super) fn reference(ty: &Type, value: Expr) -> Expr {
    if ty.is_plain() {
        value.borrow()
    } else {
        value
    }
}

/// The characters of a text that may be missing.
pub(super) fn or_none(value: Expr) -> Expr {
    value.method("as_deref", vec![]).method("unwrap_or", vec![Expr::Text("None".into())])
}
