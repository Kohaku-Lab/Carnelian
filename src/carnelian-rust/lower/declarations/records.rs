//! Record fields and the bounds of functions that read and write them.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Helper, Record, RecordField, Struct};
use crate::lower::names::name;
use crate::program::{is_public, Class, Function, Program};
use crate::stdlib::{conversion, Direction};
use crate::types::Type;

impl Lowerer<'_> {
    /// Collects public fields and defaults for the requested conversions.
    pub fn mapped(&mut self, class: &Class, program: &Program) -> Struct {
        let mut made = self.class(class);
        let uses = |mode| program.records.contains(&(class.name.clone(), mode));
        let (from_json, to_json) = (uses(Direction::FromJson), uses(Direction::ToJson));
        let (from_csv, to_csv) = (uses(Direction::FromCsv), uses(Direction::ToCsv));
        if !from_json && !to_json && !from_csv && !to_csv {
            return made;
        }

        let fields = class.fields.iter().filter(|f| is_public(&f.name)).map(|field| {
            let default = field
                .default
                .as_ref()
                .filter(|_| from_json || from_csv)
                .map(|d| self.box_arg(&d.value, field.boxed));

            RecordField {
                name: field.name.clone(),
                rust: name(&field.name),
                default,
                optional: matches!(field.ty, Type::Maybe(_)),
            }
        });
        made.record = Record { from_json, to_json, from_csv, to_csv, fields: fields.collect() };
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
