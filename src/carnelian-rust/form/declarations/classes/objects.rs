//! Data records and their shared handles.

use crate::form::declarations::classes::equal;
use crate::form::declarations::classes::families::compares_anywhere;
use crate::form::declarations::file::File;
use crate::form::declarations::traits::abilities;
use crate::form::nicer::Nicer;
use crate::form::rust::{self, Expr};
use crate::form::words::{self, Words};
use crate::homes::{keeps_when_equal, name_of};
use crate::layout;
use crate::program::{self, is_public, Param};
use crate::source::Span;
use crate::types::rust::{choose, RustKind};
use crate::types::{in_file, short, Type, TypeParam};
use std::collections::HashSet;

impl File<'_> {
    /// An object and its methods. Error classes are values without a handle.
    pub fn class(&mut self, one: &program::Class) -> rust::Struct {
        let name = layout::handle_name(&one.name);
        let mut abilities = abilities(name.clone(), one.says, &one.generics, one.span);
        (abilities.is_error, abilities.place) = (one.is_error, place(self.program, one));
        abilities.compared_as = self.compared_as(one);
        let methods = self.methods(&one.name, &one.kept, &one.methods, &mut abilities);

        let mut fields = self.members(one);
        let defaults = self.initializers(one, &mut fields);
        let mut record = words::record(self.program, &one.name);
        words::fields(&mut record, self.path, one, &fields, |param| self.default_value(param));

        let direct = one.made_directly().filter(|_| Nicer::chosen().constructors);

        rust::Struct {
            public: is_public(&one.name),
            name,
            data: layout::data_name(&one.name),
            written: short(&one.name).to_owned(),
            doc: one.doc.clone(),
            consts: self.constants(&one.consts),
            fields,

            above: self.parts_above(one),
            is_open: self.program.parents.contains(&one.name.path),
            is_copied: !self.program.uncopied.contains(&one.name.path),
            is_extended: self.program.extended.contains(&one.name.path),
            exact: self.exact(one),
            families: self.families(one),
            error: self.error_family(one),
            record,
            maker: self.maker(one, direct),
            makes_data: direct.is_some(),
            ordered_fields: one.ordered_fields(),
            defaults,

            links: recursive_fields(one),
            rounds: self.rounds(one),
            can: derived(self.program, one),
            auto_eq: is_compared(self.program, one),
            abilities,
            is_error: one.is_error,
            local_cause: self.program.causes.local.contains_key(&one.name.path),
            is_shared: !one.is_error,
            owns_parts: self.program.is_rooted(one),

            is_shown: false,
            is_cross_shown: self.program.shown.contains(&one.name.path),
            methods: self.asks_below(one, methods),
            span: one.span,
        }
    }

    /// Whether `__repr__` takes an object of this class wherever that stands.
    fn takes_any(&self, one: &program::Class) -> bool {
        let ty = Type::Class(one.name.clone(), Vec::new());
        self.program.takes_anywhere(&name_of("__repr__", Some(&one.name.path)), 0, &ty)
    }

    /// The methods that compare it with an object of a class above, each with the handle for that.
    fn compared_as(&self, one: &program::Class) -> Vec<(&'static str, String)> {
        let all = [("__eq__", "equals"), ("__lt__", "is_less"), ("__le__", "is_at_most")];
        let all = all.into_iter().filter(|_| one.parent.is_some());
        let as_other = |name| layout::compared_as(self.program, &one.name.path, name);
        all.filter_map(|(name, rust)| Some((rust, as_other(name)?))).collect()
    }

    /// The constructor, giving either data or a handle to the initialized object.
    fn maker(&mut self, one: &program::Class, direct: Option<&Type>) -> Option<rust::Function> {
        let maker = one.maker.as_ref()?;
        if let Some(ty) = direct {
            let mut owned = maker.clone();
            owned.gives_own = Some(Box::new(ty.clone()));
            return Some(self.function(&owned, Some(&one.name)));
        }
        Some(self.function(maker, Some(&one.name)))
    }

    /// Private fields initialized inside `new`, and the arguments of `Default::default`.
    fn initializers(
        &mut self,
        one: &program::Class,
        fields: &mut [rust::Field],
    ) -> Option<Vec<Expr>> {
        if one.is_error || one.maker.is_some() {
            return None;
        }

        let mut all = Some(Vec::new());
        for (param, field) in one.fields.iter().zip(fields) {
            let default = self.default_value(param);
            if param.is_hidden() {
                field.value = default.clone();
            }

            if let Some(values) = &mut all {
                match default {
                    Some(value) => values.push(value),
                    None => all = None,
                }
            }
        }
        all
    }

    /// The fields that a copy of an object gets when others can point to it: all that lead anywhere, if one
    /// may lead back.
    fn rounds(&self, one: &program::Class) -> rust::Rounds {
        let owns_keys = owns_keys(one);
        if !self.program.holds_itself(&one.name) && !owns_keys {
            return rust::Rounds::default();
        }

        let is_end = |ty: &Type| ty.is_plain() || matches!(ty, Type::Str | Type::Bytes);
        let above = layout::parts_above(self.program, one).into_iter().next();
        let count = above.as_ref().map_or(0, |(_, _, count)| *count);
        let (from_above, own) = one.fields.split_at(count);

        // What it has from above is one part of it.
        let has_more = from_above.iter().any(|field| !is_end(&field.ty));
        let above = above.filter(|_| has_more).map(|(name, ..)| name);
        let all = own.iter().filter(|field| !is_end(&field.ty));
        let own = all.map(|field| layout::field_name(&field.name));
        let fields = above.into_iter().chain(own).collect();
        rust::Rounds { fields, owns_keys }
    }

    /// A class's display wrappers, after all the functions have said what they show.
    pub fn show_class(&mut self, class: &program::Class, made: &mut rust::Struct) {
        made.is_shown = self.shown.contains(&class.name.path);
        made.abilities.says_in_place = class.says.repr && self.takes_any(class);
        made.abilities.equals_in_place =
            class.says.equal && !class.is_error && compares_anywhere(self.program, class);
        made.abilities.equal_bounds = equal::bounds(self.program, class);

        if made.is_shown || class.is_error {
            let foreign = in_file(&class.name);
            self.show_fields(&class.fields, &mut made.fields, "self.", foreign);
        }
    }

    /// Bytes need a wrapper because the Rust type alone also means a list of small numbers.
    pub(super) fn show_fields(
        &mut self,
        parts: &[Param],
        fields: &mut [rust::Field],
        prefix: &str,
        foreign: bool,
    ) {
        let mut words = Words::new(self.program, &mut self.helpers);
        for (part, field) in parts.iter().zip(fields) {
            let value = if foreign && !field.public {
                Expr::Name(format!("*self.{}()", field.reader))
            } else {
                let name = if prefix.is_empty() { &field.local } else { &field.path };
                Expr::Name(format!("{prefix}{name}"))
            };
            let value = if field.is_plain || prefix.is_empty() { value } else { value.borrow() };
            field.repr_expr = words.field_repr(&part.ty, value);
        }
    }

    /// Names for storage and bindings, and types in declaration order.
    pub(super) fn fields(&self, parts: &[Param], span: Span, of: Option<&str>) -> Vec<rust::Field> {
        let mut taken =
            self.program.consts.iter().map(|one| layout::const_name(&one.name)).collect();
        let mut readers = HashSet::new();
        parts
            .iter()
            .map(|part| {
                let mut reader = format!("__crn_field_{}", layout::snake_name(&part.name));
                while !is_public(&part.name) && !readers.insert(reader.clone()) {
                    reader.push('_');
                }

                let local = choose(&part.name, RustKind::Local, &taken);
                taken.insert(local.clone());

                rust::Field {
                    public: is_public(&part.name),
                    name: layout::field_name(&part.name),
                    path: layout::field_name(&part.name),
                    local,
                    written: part.name.clone(),
                    reader,

                    ty: if of.is_some_and(|name| layout::boxed(name, &part.ty)) {
                        format!("Box<{}>", layout::field(part))
                    } else {
                        layout::field(part)
                    },
                    is_plain: part.ty.is_plain(),
                    is_number: part.ty.widened().is_number(),

                    repr_expr: None,
                    value: None,
                    span: part.span.unwrap_or(span),
                }
            })
            .collect()
    }
}

/// The traits that Rust derives for the data of a class.
fn derived(program: &program::Program, one: &program::Class) -> Vec<String> {
    let mut can = derives(&one.derives, is_compared(program, one), false);
    without_debug(&mut can, &one.fields);
    can
}

/// Whether Rust compares two objects by their fields.
fn is_compared(program: &program::Program, one: &program::Class) -> bool {
    let ty = Type::Class(one.name.clone(), Vec::new());
    one.is_equal && !one.says.equal && !keeps_when_equal(program, &ty)
}

/// Rust does not derive `Debug` for what has a function in it.
pub(super) fn without_debug(can: &mut Vec<String>, fields: &[program::Param]) {
    if fields.iter().any(|field| field.ty.has(&|ty| matches!(ty, Type::Function(_)))) {
        can.retain(|name| name != "Debug");
    }
}

/// The traits derived directly on the data.
pub(super) fn derives(explicit: &[String], equal: bool, copy: bool) -> Vec<String> {
    let mut can = explicit.to_vec();
    for (needed, name) in [(true, "Clone"), (true, "Debug"), (copy, "Copy"), (equal, "PartialEq")] {
        if needed && !can.iter().any(|one| one == name) {
            can.push(name.to_owned());
        }
    }
    can
}

/// Optional links to another instance of this class, rather than another member of a cycle. One with other types in
/// place of the open ones is another type in Rust.
pub(super) fn recursive_fields(one: &program::Class) -> Vec<String> {
    let is_open =
        |(ty, param): (&Type, &TypeParam)| matches!(ty, Type::Param(one) if one.name == param.name);
    let is_same = |ty: &Type| match ty {
        Type::Class(name, args) => {
            name.path == one.name.path && args.iter().zip(&one.generics).all(is_open)
        }
        _ => false,
    };

    one.fields
        .iter()
        .filter(|f| !f.boxed && matches!(&f.ty, Type::Maybe(inner) if is_same(inner)))
        .map(|f| layout::field_name(&f.name))
        .collect()
}

/// Whether a table with objects as keys stands right in an object. In a copy it comes after them.
fn owns_keys(one: &program::Class) -> bool {
    let by_object = |ty: &Type| match ty {
        Type::Set(key) | Type::Dict(key, _) => key.can_change(),
        _ => false,
    };
    one.fields.iter().any(|field| matches!(&field.ty, Type::Own(of) if by_object(of)))
}

/// What tells two objects of a class apart. An error is a value without a pointer.
fn place(program: &program::Program, one: &program::Class) -> Option<&'static str> {
    if program.parents.contains(&one.name.path) {
        return Some("carnelian_std::own::kin::Handle::place");
    }
    let place = if program.is_rooted(one) { "crn::own::place" } else { "crn::place" };
    (!one.is_error).then_some(place)
}
