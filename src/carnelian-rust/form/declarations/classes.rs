//! Data records, their shared handles, and the alternatives of each enum.

use crate::form::declarations::file::File;
use crate::form::declarations::traits::abilities;
use crate::form::rust::{self, Expr};
use crate::form::words::{self, Words};
use crate::layout;
use crate::program::{self, is_public, Param};
use crate::source::Span;
use crate::types::{short, Type};

impl File<'_> {
    /// An object and its methods. Error classes are values without a handle.
    pub fn class(&mut self, one: &program::Class) -> rust::Struct {
        let name = layout::handle_name(&one.name);
        let shared = !one.is_error;
        let mut abilities = abilities(name.clone(), one.says, &one.generics, one.span);
        abilities.is_error = one.is_error;
        let methods = self.methods(&one.name, &one.kept, &one.methods, &mut abilities);

        let shown = self.shown.contains(&one.name.path);
        let mut fields = self.fields(
            &one.fields,
            one.span,
            shown,
            if shared { "self.borrow()." } else { "self." },
        );
        let defaults = self.initializers(one, &mut fields);
        let mut record = words::record(self.program, &one.name);
        words::fields(&mut record, self.path, one, &fields, |param| self.default_value(param));

        rust::Struct {
            public: is_public(&one.name),
            name,
            data: layout::data_name(&one.name),
            written: short(&one.name).to_owned(),
            doc: one.doc.clone(),
            consts: self.constants(&one.consts),
            fields,
            record,
            maker: one.maker.as_ref().map(|maker| self.function(maker, Some(&one.name))),
            ordered_fields: one.ordered_fields(),
            defaults,

            can: derives(&one.derives, one.is_equal && !one.says.equal, false),
            self_boxed: recursive_fields(one),
            auto_eq: one.is_equal && !one.says.equal,
            abilities,
            is_error: one.is_error,
            is_shared: shared,
            owns_parts: one.fields.iter().any(|field| matches!(field.ty, Type::Own(_))),

            is_shown: shown,
            is_cross_shown: self
                .program
                .shown_args
                .iter()
                .any(|ty| ty.key() == Some(&one.name.path)),
            methods,
            span: one.span,
        }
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
            if param.is_hidden() {
                field.value = self.default_value(param);
            } else if let Some(values) = &mut all {
                match self.default_value(param) {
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
        let is_shown = self.shown.contains(&one.name);

        let variants = one
            .variants
            .iter()
            .map(|case| rust::Variant {
                name: layout::variant_name(&case.name),
                written: case.name.clone(),
                fields: self.fields(&case.parts, case.span, is_shown, ""),
                span: case.span,
            })
            .collect();

        rust::Enum {
            name,
            public: is_public(&one.name),
            written: short(&one.name).to_owned(),
            doc: one.doc.clone(),
            can: derives(&one.derives, one.is_equal && !one.says.equal, abilities.is_plain),
            abilities,
            variants,
            methods,
            is_shown,
            consts: self.constants(&one.consts),

            union: self.program.union_names.get(&one.name).map(|names| rust::Union {
                aliases: names.iter().map(|s| layout::type_name(s)).collect(),
                ..rust::Union::default()
            }),
            record: words::record(self.program, &one.name),
            span: one.span,
        }
    }

    /// Names for storage and for local bindings, plus a display wrapper where the type needs one.
    fn fields(
        &mut self,
        parts: &[Param],
        span: Span,
        shown: bool,
        prefix: &str,
    ) -> Vec<rust::Field> {
        let mut words = Words::new(self.program, &mut self.helpers);
        parts
            .iter()
            .map(|part| {
                let name = layout::field_name(&part.name);
                let is_plain = part.ty.is_plain();

                let repr_expr = if shown {
                    let value = Expr::Name(format!("{prefix}{name}"));
                    let value = if is_plain || prefix.is_empty() { value } else { value.borrow() };
                    words.field_repr(&part.ty, value)
                } else {
                    None
                };

                rust::Field {
                    public: is_public(&part.name),
                    name,
                    local: layout::name(&part.name),
                    written: part.name.clone(),
                    ty: layout::field(part),
                    is_plain,

                    repr_expr,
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

/// Recursive fields pointing to this very type, rather than another member of its cycle.
fn recursive_fields(one: &program::Class) -> Vec<String> {
    one.fields
        .iter()
        .filter(|f| f.boxed && f.ty.bare().key() == Some(&one.name.path))
        .map(|f| layout::field_name(&f.name))
        .collect()
}
