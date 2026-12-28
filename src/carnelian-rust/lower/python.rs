//! What Python may use of a program.

use crate::lower::declarations::Lowerer;
use crate::lower::errors::full_name;
use crate::lower::forms::{
    Binding, Expr, Helper, Owns, PyClass, PyDefault, PyFunction, PyParam, Way,
};
use crate::lower::names::{method_name, name, type_name};
use crate::lower::types::owned;
use crate::program::{is_public, Class, Function, Keeps, Mode, Param, Program};
use crate::types::Type;

impl Lowerer<'_> {
    /// The binding of a program that has something for Python.
    pub fn python(&mut self, program: &Program) -> Option<Binding> {
        let classes = |lowerer: &mut Self, is_error: bool| -> Vec<PyClass> {
            let all = program.classes.iter();
            let shown = all.filter(|one| one.is_python && one.is_error == is_error);
            shown.map(|one| lowerer.python_class(one)).collect()
        };
        let (errors, classes) = (classes(self, true), classes(self, false));

        let functions = program.functions.iter().filter(|one| one.is_python);
        let functions: Vec<PyFunction> =
            functions.map(|one| self.python_function(one, None)).collect();

        let is_empty = classes.is_empty() && errors.is_empty() && functions.is_empty();
        let reads_numbers = self.helpers.contains(&Helper::ParseError);
        (!is_empty).then_some(Binding { classes, errors, functions, reads_numbers })
    }

    /// A class. Python cannot call the methods of an error.
    fn python_class(&mut self, one: &Class) -> PyClass {
        let fields = one.fields.iter().map(|field| {
            let mut param = self.python_param(field, Way::Value);
            param.is_public = is_public(&field.name);
            param
        });
        let fields = fields.collect();

        let methods = one.methods.iter().filter(|method| is_public(&method.name) && !one.is_error);
        let methods = methods.map(|method| self.python_function(method, Some(&one.name)));

        PyClass { name: type_name(&one.name), fields, methods: methods.collect(), span: one.span }
    }

    /// A function, or a method of `class`.
    fn python_function(&mut self, one: &Function, class: Option<&str>) -> PyFunction {
        let params = one.params.iter().map(|param| self.python_param(param, way(param)));
        let params = params.collect();

        let is_several = one.raises.len() > 1;
        let raised = self.raised_type(&full_name(&one.name, class), &one.raises);

        // What it raises, and how much of its result is new.
        let raises = one.raises.iter().map(|error| type_name(error)).collect();
        let owns = match one.keeps {
            Keeps::Nothing => Owns::All,
            Keeps::Inside => Owns::Outside,
            Keeps::Itself => Owns::Nothing,
        };

        PyFunction {
            name: one.name.clone(),
            rust: if class.is_some() { method_name(&one.name) } else { name(&one.name) },
            changes: one.receiver == Some(Mode::Mutable),
            params,
            gives: one.gives.clone(),
            gives_rust: outside(&one.gives),
            owns,
            raises,
            raises_as: raised.filter(|_| is_several),
            span: one.span,
        }
    }

    /// A parameter that is given in this way.
    fn python_param(&mut self, one: &Param, way: Way) -> PyParam {
        let default = one.default.as_ref().map(|default| PyDefault {
            value: match way {
                Way::Text => self.read(&default.value),
                _ => without_types(self.owned(&default.value)),
            },
            written: default.written.clone(),
        });

        PyParam {
            name: name(&one.name),
            ty: one.ty.clone(),
            rust: outside(&one.ty),
            way,
            default,
            is_public: true,
        }
    }
}

/// A default without the types of what is empty in it. Those are known from the parameter, and have other
/// names in the binding.
fn without_types(value: Expr) -> Expr {
    match value {
        Expr::NoItemsOf(_) => Expr::NoItems,
        Expr::NoEntriesOf(_) => Expr::NoEntries,
        Expr::Items(items) => Expr::Items(items.into_iter().map(without_types).collect()),
        Expr::Entries(entries) => {
            let entries = entries.into_iter().map(|(key, one)| (key, without_types(one)));
            Expr::Entries(entries.collect())
        }
        value => value,
    }
}

/// How Python gives an argument.
fn way(param: &Param) -> Way {
    match (param.mode, &param.ty) {
        (Mode::Read, Type::Str) => Way::Text,
        (Mode::Read, Type::List(_) | Type::Dict(..)) => Way::Look,
        (Mode::Read, Type::Class(_)) => Way::Object,

        (Mode::Mutable, Type::List(_)) => Way::ChangedList,
        (Mode::Mutable, Type::Dict(..)) => Way::ChangedDict,
        (Mode::Mutable, _) => Way::ChangedObject,
        _ => Way::Value,
    }
}

/// The Rust type of a value, seen from a module inside of the file.
fn outside(ty: &Type) -> String {
    match ty {
        Type::List(item) => format!("Vec<{}>", outside(item)),
        Type::Dict(key, value) => {
            format!("indexmap::IndexMap<{}, {}>", outside(key), outside(value))
        }
        Type::Class(name) => format!("super::{}", type_name(name)),
        ty => owned(ty),
    }
}
