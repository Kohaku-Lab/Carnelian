//! What a class has from those above it, and the classes that are a kind of each other.

use crate::check::INIT;
use crate::form::declarations::file::File;
use crate::form::rust;
use crate::layout;
use crate::program::{self, is_public, Class};
use crate::types::in_file;

impl File<'_> {
    /// All fields of a class, each with the way that leads to it.
    pub(super) fn members(&self, one: &Class) -> Vec<rust::Field> {
        let mut fields = self.fields(&one.fields, one.span, None);
        for (field, param) in fields.iter_mut().zip(&one.fields) {
            field.path = layout::field_path(self.program, &one.name.path, &param.name);
        }
        fields
    }

    /// The parts that an object has from the classes above, the nearest first.
    pub(super) fn parts_above(&self, one: &Class) -> Vec<rust::Above> {
        let all = layout::parts_above(self.program, one).into_iter();
        all.map(|(name, ty, count)| rust::Above { name, ty, count }).collect()
    }

    /// The trait and implementations needed by each `any Class` in this file.
    pub fn kinds(&mut self) -> Vec<rust::Kinds> {
        let program = self.program;
        let all = || program.classes.iter().chain(&program.others);
        let asked = program.any_classes.iter();
        let found = asked.filter_map(|name| all().find(|class| class.name.path == *name));
        found.map(|base| self.kinds_of(base)).collect()
    }

    /// The trait of one class, and those of its kinds that are in this file.
    fn kinds_of(&mut self, base: &Class) -> rust::Kinds {
        let name = &base.name.path;
        let fields = base.fields.iter();
        let fields = fields
            .map(|one| (layout::field_name(&one.name), layout::field(one), one.ty.is_plain()));
        let methods = base.methods.iter().filter(|method| in_family(method));

        rust::Kinds {
            name: layout::any_name(name, true),
            of: layout::handle_name(&base.name),
            is_shared: !base.is_error,
            public: is_public(name),
            defines: !in_file(name),
            above: base.kept.iter().map(|one| layout::type_name(one)).collect(),

            fields: fields.collect(),
            methods: methods.map(|method| self.head(method, Some(name))).collect(),
            kinds: self.classes_of_kind(base),
            span: base.span,
        }
    }

    /// The classes of this file that are the class `base` or below it.
    fn classes_of_kind(&self, base: &Class) -> Vec<rust::Kind> {
        let program = self.program;
        let all = || program.classes.iter().chain(&program.others);
        let parent = |of: &str| all().find(|one| one.name.path == of)?.parent.as_deref();
        let is_kind = |class: &&Class| {
            let mut line = std::iter::successors(Some(&*class.name.path), |of| parent(of));
            line.any(|of| of == base.name.path)
        };

        let kind = |class: &Class| {
            let path =
                |one: &program::Param| layout::field_path(program, &class.name.path, &one.name);
            rust::Kind {
                name: layout::handle_name(&class.name),
                fields: base.fields.iter().map(path).collect(),
                span: class.span,
            }
        };
        program.classes.iter().filter(is_kind).map(kind).collect()
    }
}

/// Instance methods available on a family, excluding the copies made for `super()`.
fn in_family(method: &program::Function) -> bool {
    method.contract.is_none()
        && method.above_of.is_none()
        && method.receiver.is_some()
        && method.generics.is_empty()
        && method.name != INIT
        && !method.name.starts_with("__")
}
