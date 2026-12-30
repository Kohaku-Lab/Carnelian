//! Record fields and the bounds of functions that read and write them.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Helper, Record, RecordField, Struct};
use crate::lower::names::field_name;
use crate::program::{is_public, Class, Function, Program};
use crate::stdlib::{conversion, field_parser, Direction};
use crate::types::Type;

impl Record {
    /// Selects the conversions used by this file and its callers.
    pub fn for_type(program: &Program, name: &str) -> Self {
        let uses = |mode| program.records.contains(&(name.to_owned(), mode));
        Self {
            from_json: uses(Direction::FromJson),
            to_json: uses(Direction::ToJson),
            from_csv: uses(Direction::FromCsv),
            to_csv: uses(Direction::ToCsv),
            ..Self::default()
        }
    }
}

impl Lowerer<'_> {
    /// Collects public fields and defaults for the requested conversions.
    pub fn mapped(&mut self, class: &Class, program: &Program) -> Struct {
        let mut made = self.class(class);
        made.record = Record::for_type(program, &class.name);
        let record = &mut made.record;
        if !record.from_json && !record.to_json && !record.from_csv && !record.to_csv {
            return made;
        }
        if let Some(module) =
            self.file.name.strip_prefix("std/").and_then(|s| s.strip_suffix(".crn"))
        {
            record.parser = field_parser(module, &class.name);
            return made;
        }

        let fields = class.fields.iter().filter(|f| is_public(&f.name)).map(|field| {
            let default = field
                .default
                .as_ref()
                .filter(|_| record.from_json || record.from_csv)
                .map(|d| self.first_value(&d.value, field));

            RecordField {
                name: field.name.clone(),
                rust: field_name(&field.name, class.is_error),
                default,
                optional: matches!(field.ty, Type::Maybe(_)),
            }
        });
        record.fields = fields.collect();
        made
    }

    /// Includes a record bound for the corresponding standard library entry point.
    pub fn function_generics(&mut self, function: &Function, class: Option<&str>) -> String {
        let module = self.file.name.strip_prefix("std/").and_then(|name| name.strip_suffix(".crn"));
        let direction = module.and_then(|module| match class {
            Some(class) => conversion(&format!("{module}::{class}"), &function.name),
            None => conversion(module, &function.name),
        });
        let Some(direction) = direction else { return self.generics(&function.generics) };

        if module == Some("json") {
            self.needs(Helper::JsonRecords);
        }
        if module != Some("http") && matches!(direction, Direction::ToJson | Direction::ToCsv) {
            self.needs(Helper::FloatText);
        }
        format!("<T: carnelian_std::{direction:?}>")
    }
}
