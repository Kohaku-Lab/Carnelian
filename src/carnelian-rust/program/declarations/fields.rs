//! What a parameter or a field says by itself.

use crate::program::{is_public, Class, ExprKind, Mode, Param, Program, StmtKind, Variant};
use crate::types::Type;

impl Param {
    /// One that nothing is said about but its name, its type and what happens to it.
    pub fn new(name: &str, ty: Type, mode: Mode) -> Self {
        Self {
            mode,
            passing: Default::default(),
            name: name.to_owned(),
            ty,

            is_open: false,
            is_view: false,
            boxed: false,
            default: None,
            span: None,
        }
    }

    /// Whether a field is none of what makes an object: it stays in its file, and has a value by itself.
    pub fn is_hidden(&self) -> bool {
        !is_public(&self.name) && self.default.is_some()
    }
}

impl Class {
    /// Whether something stands right inside of its objects.
    pub fn owns_parts(&self) -> bool {
        self.fields.iter().any(|field| matches!(field.ty, Type::Own(_)))
    }

    /// The record returned by a constructor that needs no handle for `self`.
    pub fn made_directly(&self) -> Option<&Type> {
        let last = self.maker.as_ref()?.body.last()?;
        let StmtKind::Return(Some(value)) = &last.kind else { return None };
        (!self.is_error && matches!(value.kind, ExprKind::Fields { .. })).then_some(&value.ty)
    }

    /// Whether the caller must fill private fields in sequence with the public ones.
    pub fn ordered_fields(&self) -> bool {
        !self.is_error && self.maker.is_none() && self.fields.iter().any(Param::is_hidden)
    }

    /// The places of the fields that are none of what makes an object.
    pub fn hidden(&self) -> Vec<usize> {
        let fields = self.fields.iter().enumerate();
        let hidden = fields.filter(|(_, field)| !self.is_error && field.is_hidden());
        hidden.map(|(at, _)| at).collect()
    }
}

impl Program {
    /// The variants of an enum, also of one from another file.
    pub fn variants(&self, of: &str) -> &[Variant] {
        let mut all = self.enums.iter().chain(&self.other_enums);
        all.find(|one| one.name == of).map_or(&[], |one| &one.variants)
    }
}
