//! The alternatives of each enum.

use crate::form::declarations::classes::objects::{derives, without_debug};
use crate::form::declarations::file::File;
use crate::form::declarations::traits::abilities;
use crate::form::rust;
use crate::form::words;
use crate::homes::keeps_when_equal;
use crate::layout;
use crate::program::{self, is_public};
use crate::types::{short, Type};

impl File<'_> {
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
        let is_other = union.as_ref().is_some_and(|u| u.compare_numbers);
        let can = derived(self.program, one, abilities.is_plain, is_other);

        rust::Enum {
            name,
            public: is_public(&one.name),
            written: short(&one.name).to_owned(),
            doc: one.doc.clone(),
            can,
            abilities,
            variants,

            goes_round: self.program.holds_itself(&one.name),
            is_copied: !self.program.uncopied.contains(&one.name),
            methods,
            is_shown: false,
            consts: self.constants(&one.consts),
            union,
            record: words::record(self.program, &one.name),
            span: one.span,
        }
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

    /// An enum's payloads are already borrowed by the match in its representation.
    pub fn show_enum(&mut self, one: &program::Enum, made: &mut rust::Enum) {
        made.is_shown = self.shown.contains(&one.name);
        if made.is_shown {
            for (case, variant) in one.variants.iter().zip(&mut made.variants) {
                self.show_fields(&case.parts, &mut variant.fields, "", false);
            }
        }
    }
}

/// What Rust writes for an enum by itself. `is_other` is for one that compares its numbers in a way of its own.
fn derived(
    program: &program::Program,
    one: &program::Enum,
    is_plain: bool,
    is_other: bool,
) -> Vec<String> {
    let is_said = one.says.equal || is_other || keeps_when_equal(program, &one.ty);
    let equal = one.is_equal && !is_said;
    let mut can = derives(&one.derives, equal, is_plain);
    one.variants.iter().for_each(|case| without_debug(&mut can, &case.parts));

    if one.ty.is_key() && !one.says.hash && equal {
        for name in ["Eq", "Hash"] {
            if !can.iter().any(|item| item == name) {
                can.push(name.to_owned());
            }
        }
    }
    can
}
