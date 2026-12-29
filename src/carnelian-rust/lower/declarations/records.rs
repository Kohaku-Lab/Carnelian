//! Record fields and the bounds of functions that read and write them.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Helper, Record, Struct};
use crate::lower::names::name;
use crate::program::{is_public, Class, Function, Program};
use crate::stdlib::{conversion, Direction};

impl Lowerer<'_> {
    /// Collects public fields and defaults for the requested conversions.
    pub fn mapped(&mut self, class: &Class, program: &Program) -> Struct {
        let mut made = self.class(class);
        let uses = |mode| program.records.contains(&(class.name.clone(), mode));
        let (read, write) = (uses(Direction::Read), uses(Direction::Write));
        if !read && !write {
            return made;
        }

        let fields = class.fields.iter().filter(|f| is_public(&f.name)).map(|field| {
            let default = field
                .default
                .as_ref()
                .filter(|_| read)
                .map(|d| self.box_arg(&d.value, field.boxed));
            (field.name.clone(), name(&field.name), default)
        });
        made.record = Record { read, write, fields: fields.collect() };
        made
    }

    /// Includes a record bound for the corresponding standard library entry point.
    pub fn function_generics(&mut self, function: &Function, class: Option<&str>) -> String {
        let module = self.file.name.strip_prefix("std/").and_then(|name| name.strip_suffix(".crn"));
        let direction =
            module.filter(|_| class.is_none()).and_then(|m| conversion(m, &function.name));
        let Some(direction) = direction else { return self.generics(&function.generics) };

        if module == Some("json") {
            self.needs(Helper::JsonRecords);
            self.needs(Helper::FloatText);
        }
        let bound = match direction {
            Direction::Read => "FromJson",
            Direction::Write => "ToJson",
        };
        format!("<T: carnelian_std::{bound}>")
    }
}
