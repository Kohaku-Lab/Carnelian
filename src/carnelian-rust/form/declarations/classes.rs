//! Data records, their shared handles, and the alternatives of each enum.

use crate::form::declarations::file::File;
use crate::form::declarations::traits::abilities;
use crate::form::rust::{self, Expr};
use crate::form::words::{self, Words};
use crate::layout;
use crate::program::{self, is_public, Param};
use crate::source::Span;
use crate::types::rust::{choose, RustKind};
use crate::types::{short, Type};

impl File<'_> {
    /// An object and its methods. Error classes are values without a handle.
    pub fn class(&mut self, one: &program::Class) -> rust::Struct {
        let name = layout::handle_name(&one.name);
        let shared = !one.is_error;
        let mut abilities = abilities(name.clone(), one.says, &one.generics, one.span);
        abilities.place = place(one);
        abilities.is_error = one.is_error;
        let methods = self.methods(&one.name, &one.kept, &one.methods, &mut abilities);

        let mut fields = self.fields(&one.fields, one.span, None);
        let defaults = self.initializers(one, &mut fields);
        let mut record = words::record(self.program, &one.name);
        words::fields(&mut record, self.path, one, &fields, |param| self.default_value(param));

        let direct =
            one.made_directly().filter(|_| crate::form::nicer::Nicer::chosen().constructors);
        let maker = self.maker(one, direct);
        let mut can = derives(&one.derives, one.is_equal && !one.says.equal, false);
        if one.fields.iter().any(|f| f.ty.has(&|ty| matches!(ty, Type::Function(_)))) {
            can.retain(|name| name != "Debug");
        }

        rust::Struct {
            public: is_public(&one.name),
            name,
            data: layout::data_name(&one.name),
            written: short(&one.name).to_owned(),
            doc: one.doc.clone(),
            consts: self.constants(&one.consts),
            fields,
            record,

            maker,
            makes_data: direct.is_some(),
            ordered_fields: one.ordered_fields(),
            defaults,

            can,
            links: recursive_fields(one),
            rounds: self.rounds(one),
            auto_eq: one.is_equal && !one.says.equal,
            abilities,
            is_error: one.is_error,
            local_cause: self.program.causes.local.contains_key(&one.name.path),
            is_shared: shared,
            owns_parts: owns_parts(one),

            is_shown: false,
            is_cross_shown: self.program.shown.contains(&one.name.path),
            methods,
            span: one.span,
        }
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

    /// The payload of each variant is laid out independently, in source order.
    pub fn enumeration(&mut self, one: &program::Enum) -> rust::Enum {
        let name = layout::type_name(&one.name);
        let mut abilities = abilities(name.clone(), one.says, &[], one.span);
        abilities.is_plain = one.ty.is_plain();
        let methods = self.methods(&one.name, &one.kept, &one.methods, &mut abilities);

        let variants = one
            .variants
            .iter()
            .map(|case| rust::Variant {
                name: layout::variant_name(&case.name),
                written: case.name.clone(),
                fields: self.fields(&case.parts, case.span, Some(&one.name)),
                span: case.span,
            })
            .collect();

        let union = self.union(one);
        let equal =
            one.is_equal && !one.says.equal && !union.as_ref().is_some_and(|u| u.compare_numbers);
        let mut can = derives(&one.derives, equal, abilities.is_plain);
        if one.ty.is_key() && !one.says.hash && equal {
            for name in ["Eq", "Hash"] {
                if !can.iter().any(|item| item == name) {
                    can.push(name.to_owned());
                }
            }
        }

        rust::Enum {
            name,
            public: is_public(&one.name),
            written: short(&one.name).to_owned(),
            doc: one.doc.clone(),
            can,
            abilities,
            variants,
            goes_round: self.program.holds_itself(&one.name),
            methods,
            is_shown: false,
            consts: self.constants(&one.consts),

            union,
            record: words::record(self.program, &one.name),
            span: one.span,
        }
    }

    /// The fields that a copy of an object gets when others can point to it: all that lead anywhere, if one
    /// may lead back.
    fn rounds(&self, one: &program::Class) -> rust::Rounds {
        let owns_keys = owns_keys(one);
        if !self.program.holds_itself(&one.name) && !owns_keys {
            return rust::Rounds::default();
        }

        let is_end = |ty: &Type| ty.is_plain() || matches!(ty, Type::Str | Type::Bytes);
        let all = one.fields.iter().filter(|field| !is_end(&field.ty));
        let fields = all.map(|field| layout::field_name(&field.name)).collect();
        rust::Rounds { fields, owns_keys }
    }

    /// A union has one variant per type. Different numeric variants compare by value.
    fn union(&mut self, one: &program::Enum) -> Option<rust::Union> {
        let members = &one.ty.union()?.members;
        let aliases = self.program.union_names.get(&one.name).into_iter().flatten();
        let compare_numbers = members.iter().filter(|ty| ty.is_number()).count() > 1;
        if members.contains(&Type::Int) && members.contains(&Type::Float) {
            self.helpers.insert(rust::Helper::Exact);
        }

        Some(rust::Union {
            aliases: aliases.map(|s| layout::type_name(s)).collect(),
            compare_numbers,
            hash_numbers: compare_numbers && one.ty.is_key(),
            ..rust::Union::default()
        })
    }

    /// A class's display wrappers, after all the functions have said what they show.
    pub fn show_class(&mut self, class: &program::Class, made: &mut rust::Struct) {
        made.is_shown = self.shown.contains(&class.name.path);
        if made.is_shown || class.is_error {
            let foreign = crate::types::in_file(&class.name);
            self.show_fields(&class.fields, &mut made.fields, "self.", foreign);
        }
    }

    /// An enum's payloads are already borrowed by the match in its representation.
    pub fn show_enum(&mut self, one: &program::Enum, made: &mut rust::Enum) {
        made.is_shown = self.shown.contains(&one.name);
        if made.is_shown {
            for (case, variant) in one.variants.iter().zip(&mut made.variants) {
                self.show_fields(&case.parts, &mut variant.fields, "", false);
            }
        }
    }

    /// Bytes need a wrapper because the Rust type alone also means a list of small numbers.
    fn show_fields(
        &mut self,
        parts: &[Param],
        fields: &mut [rust::Field],
        prefix: &str,
        foreign: bool,
    ) {
        let mut words = Words::new(self.program, &mut self.helpers);
        for (part, field) in parts.iter().zip(fields) {
            let value = if foreign && !field.public {
                Expr::Name(format!("*self.__crn_field_{}()", field.written))
            } else {
                let name = if prefix.is_empty() { &field.local } else { &field.name };
                Expr::Name(format!("{prefix}{name}"))
            };
            let value = if field.is_plain || prefix.is_empty() { value } else { value.borrow() };
            field.repr_expr = words.field_repr(&part.ty, value);
        }
    }

    /// Names for storage and bindings, and types in declaration order.
    fn fields(&self, parts: &[Param], span: Span, of: Option<&str>) -> Vec<rust::Field> {
        let mut taken =
            self.program.consts.iter().map(|one| layout::const_name(&one.name)).collect();
        parts
            .iter()
            .map(|part| {
                let local = choose(&part.name, RustKind::Local, &taken);
                taken.insert(local.clone());

                rust::Field {
                    public: is_public(&part.name),
                    name: layout::field_name(&part.name),
                    local,
                    written: part.name.clone(),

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

/// The traits derived directly on the data.
fn derives(explicit: &[String], equal: bool, copy: bool) -> Vec<String> {
    let mut can = explicit.to_vec();
    for (needed, name) in [(true, "Clone"), (true, "Debug"), (copy, "Copy"), (equal, "PartialEq")] {
        if needed && !can.iter().any(|one| one == name) {
            can.push(name.to_owned());
        }
    }
    can
}

/// Optional links to another instance of this class, rather than another member of a cycle.
fn recursive_fields(one: &program::Class) -> Vec<String> {
    one.fields
        .iter()
        .filter(|f| {
            !f.boxed && matches!(&f.ty, Type::Maybe(inner) if inner.key() == Some(&one.name.path))
        })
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

/// Whether something stands right in an object, which has to know of the names for it.
fn owns_parts(one: &program::Class) -> bool {
    one.fields.iter().any(|field| matches!(field.ty, Type::Own(_)))
}

/// What tells two objects of a class apart. An error is a value without a pointer.
fn place(one: &program::Class) -> Option<&'static str> {
    let place = if owns_parts(one) { "crn::own::place" } else { "crn::place" };
    (!one.is_error).then_some(place)
}
