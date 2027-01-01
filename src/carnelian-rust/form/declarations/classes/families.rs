//! What a class has from those above it, and the classes that are a kind of each other.

use crate::check::INIT;
use crate::form::declarations::classes::objects::recursive_fields;
use crate::form::declarations::file::File;
use crate::form::rust;
use crate::form::words::{self, Words};
use crate::homes::name_of;
use crate::layout;
use crate::program::{self, is_public, Class};
use crate::types::Type;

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
        let public = |ty: &str| is_public(ty.rsplit("::").next().unwrap_or(ty));
        all.map(|(name, ty, count)| rust::Above { public: public(&ty), name, ty, count }).collect()
    }

    /// The handle to an object of exactly this class.
    pub(super) fn exact(&self, one: &Class) -> String {
        match self.program.parents.contains(&one.name.path) {
            true => layout::exact_name(&one.name),
            false => layout::handle_name(&one.name),
        }
    }

    /// The open classes that a class is a kind of, the nearest first.
    pub(super) fn families(&mut self, one: &Class) -> Vec<rust::Family> {
        if one.is_error {
            return Vec::new();
        }
        let program = self.program;
        let find = |name: &str| {
            program.classes.iter().chain(&program.others).find(|class| class.name.path == name)
        };
        let mut line: Vec<&Class> = program.above(one).filter_map(find).collect();
        if program.parents.contains(&one.name.path) {
            line.insert(0, find(&one.name.path).expect("a class of the program"));
        }

        let parts = layout::parts_above(program, one);
        let above = |of: &Class| {
            let data = layout::data_name(&of.name);
            let at = parts.iter().position(|(_, ty, _)| *ty == data);
            let names = at.map_or(&[][..], |at| &parts[..=at]).iter();
            names.map(|(name, ..)| name.as_str()).collect::<Vec<_>>().join(".")
        };
        let open = line.into_iter().filter(|of| program.parents.contains(&of.name.path));
        open.map(|of| rust::Family {
            kind: layout::kind_name(&of.name),
            handle: layout::handle_name(&of.name),
            data: layout::data_name(&of.name),
            path: above(of),
            to_json: words::record(program, &of.name).to_json,
            to_csv: words::record(program, &of.name).to_csv,
            crosses: program.needs.goes_to_python
                && layout::goes_between_threads(program, &Type::Class(of.name.clone(), Vec::new())),
            compares_anywhere: compares_anywhere(program, of),
            links: recursive_fields(of),
            methods: self.asked(of),
            is_top: of.parent.is_none(),
        })
        .collect()
    }

    /// Shows every class that somebody may show as one of a class above it, if it can be shown.
    pub fn show_families(&mut self) {
        let program = self.program;
        let is_open = |class: &Class| program.parents.contains(&class.name.path);
        let mut words = Words::new(program, &mut self.helpers);
        for class in program.classes.iter().filter(|one| !one.is_error) {
            if is_open(class) {
                words.need(rust::Helper::Repr);
            }

            let ty = Type::Class(class.name.clone(), Vec::new());
            let is_member =
                is_open(class) || program.above(class).any(|of| program.parents.contains(of));
            if is_member && is_text(program, &ty, &mut Vec::new()) {
                words.describe(&ty);
            }
        }
        let shown = words.shown_types;
        self.shown.extend(shown);
    }

    /// The methods that a class has and no class above it.
    fn asked(&mut self, of: &Class) -> Vec<rust::Asked> {
        let program = self.program;
        let above: Vec<&str> = program.above(of).collect();
        let is_known = |name: &str| {
            let mut all = program.classes.iter().chain(&program.others);
            all.any(|one| {
                above.contains(&one.name.path.as_str())
                    && one.methods.iter().any(|method| method.name == name)
            })
        };

        let methods = of.methods.iter().filter(|one| is_asked(one) && !is_known(&one.name));
        let asked = methods.map(|method| {
            let mut function = self.head(method, Some(&of.name));
            function.public = is_public(&method.name);
            let of = method.contract.as_deref().map(layout::type_name);
            rust::Asked { function, of, in_class: None }
        });
        let mut asked: Vec<_> = asked.collect();
        asked.extend(self.asked_of_class(of));
        asked
    }

    /// The constants and the methods of a class itself which no class above it has.
    fn asked_of_class(&mut self, of: &Class) -> Vec<rust::Asked> {
        let program = self.program;
        let find = |name: &str| {
            program.classes.iter().chain(&program.others).find(|one| one.name.path == name)
        };
        let above: Vec<&Class> = program.above(of).filter_map(find).collect();

        let is_used = |name: &str| program.asks.of_class.contains(name);
        let is_new =
            |name: &str| above.iter().all(|one| one.consts.iter().all(|it| it.name != name));
        let consts = of.consts.iter().filter(|one| is_used(&one.name) && is_new(&one.name));
        let consts: Vec<_> = consts.cloned().collect();

        let consts = self.constants(&consts).into_iter().zip(&consts);
        let consts: Vec<_> = consts
            .map(|(made, one)| {
                let call = if made.is_made { "()" } else { "" };
                let name = layout::const_name(&one.name);
                let by = if made.is_made && !made.thread_local { "&" } else { "" };

                let function = rust::Function::asks(name, format!("{by}{}", made.ty), one.span);
                rust::Asked { function, of: None, in_class: Some(format!("{}{call}", made.name)) }
            })
            .collect();

        let is_new =
            |name: &str| above.iter().all(|one| one.methods.iter().all(|it| it.name != name));
        let is_static = |one: &&program::Function| {
            one.receiver.is_none() && one.generics.is_empty() && one.name != INIT
        };

        let methods = of.methods.iter().filter(|one| is_static(one) && is_used(&one.name));
        let methods = methods.filter(|one| is_new(&one.name)).map(|method| {
            let mut function = self.head(method, Some(&of.name));
            let names = function.params.iter().map(|one| one.name.as_str()).collect::<Vec<_>>();
            let in_class = Some(format!("{}({})", function.name, names.join(", ")));
            function.public = true;
            function.receiver = Some("&self");
            function.has_upper |= layout::has_upper(&function.name);
            rust::Asked { function, of: None, in_class }
        });
        consts.into_iter().chain(methods).collect()
    }
}

/// Whether the `__eq__` of a class takes two of it wherever they stand.
pub(super) fn compares_anywhere(program: &program::Program, of: &Class) -> bool {
    let ty = Type::Class(of.name.clone(), Vec::new());
    let name = name_of("__eq__", Some(&of.name.path));
    let is_own = layout::compared_as(program, &of.name.path, "__eq__").is_none();
    is_own && [0, 1].iter().all(|at| program.takes_anywhere(&name, *at, &ty))
}

/// Whether everything in a value can be written as text.
fn is_text<'a>(program: &'a program::Program, ty: &'a Type, seen: &mut Vec<&'a str>) -> bool {
    match ty.held() {
        Type::Function(_) | Type::Iterator(_) | Type::Any(..) | Type::Rust(_) | Type::Param(_) => {
            false
        }
        Type::List(item) | Type::Set(item) | Type::Maybe(item) => is_text(program, item, seen),
        Type::Dict(key, item) => is_text(program, key, seen) && is_text(program, item, seen),
        Type::Tuple(parts) => parts.iter().all(|part| is_text(program, part, seen)),

        Type::Class(name, _) if !seen.contains(&name.path.as_str()) => {
            seen.push(&name.path);
            let mut all = program.classes.iter().chain(&program.others);
            let class = all.find(|one| one.name.path == name.path);
            class.is_none_or(|one| {
                one.says.repr || one.fields.iter().all(|field| is_text(program, &field.ty, seen))
            })
        }

        Type::Enum(one) if !seen.contains(&one.name.as_str()) => {
            seen.push(&one.name);
            let mut parts = program.variants(&one.name).iter().flat_map(|case| &case.parts);
            parts.all(|part| is_text(program, &part.ty, seen))
        }
        _ => true,
    }
}

/// Whether the object at hand decides which method runs. One for `super()` belongs to one class.
fn is_asked(method: &program::Function) -> bool {
    let is_method = method.above_of.is_none() && method.receiver.is_some();
    is_method && method.generics.is_empty() && method.name != INIT
}
