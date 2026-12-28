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

        PyClass {
            name: type_name(&one.name),
            python: one.name.clone(),
            doc: one.doc.clone(),
            fields,
            methods: methods.collect(),
            span: one.span,
        }
    }

    /// A function, or a method of `class`.
    fn python_function(&mut self, one: &Function, class: Option<&str>) -> PyFunction {
        let params = one.params.iter().map(|param| self.python_param(param, way(param)));
        let mut params: Vec<PyParam> = params.collect();
        let itself = class.filter(|_| one.receiver == Some(Mode::Mutable));
        meet(&mut params, itself);

        let is_several = one.raises.len() > 1;
        let raised = self.raised_type(&full_name(&one.name, class), &one.raises);

        // What it raises, and how much of its result is new.
        let raises = one.raises.iter().map(|error| type_name(error)).collect();
        let owns = match one.keeps {
            Keeps::Nothing => Owns::All,
            Keeps::Inside => Owns::Outside,
            Keeps::Itself => Owns::Nothing,
        };
        let meets_itself = params.iter().any(|param| param.meets.iter().any(|one| one == "self"));

        PyFunction {
            name: one.name.clone(),
            doc: one.doc.clone(),
            rust: if class.is_some() { method_name(&one.name) } else { name(&one.name) },
            changes: one.receiver == Some(Mode::Mutable),
            meets_itself,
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
            meets: Vec::new(),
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

        Expr::Call { function, args } if function == "Some" => {
            Expr::Call { function, args: args.into_iter().map(without_types).collect() }
        }
        Expr::Items(items) => Expr::Items(items.into_iter().map(without_types).collect()),
        Expr::Entries(entries) => {
            let entries = entries.into_iter().map(|(key, one)| (key, without_types(one)));
            Expr::Entries(entries.collect())
        }
        value => value,
    }
}

/// Notes which arguments could be the same as one that changes, or have it in them. `itself` is the
/// class of a method that changes its object.
fn meet(params: &mut [PyParam], itself: Option<&str>) {
    let changed = params
        .iter()
        .enumerate()
        .filter(|(_, param)| param.way.is_changed() || param.way == Way::ChangedObject);
    let changed: Vec<(usize, String, Type)> =
        changed.map(|(at, param)| (at, param.name.clone(), param.ty.clone())).collect();

    for (at, param) in params.iter_mut().enumerate() {
        // Of two that both change, the second looks at the first.
        let others = changed.iter().filter(|(other, _, ty)| {
            let is_first = param.way.is_changed() && *other > at;
            *other != at && !is_first && may_hold(&param.ty, ty)
        });
        param.meets = others.map(|(_, name, _)| name.clone()).collect();

        let class = itself.map(|name| Type::Class(name.to_owned()));
        if class.is_some_and(|class| may_hold(&param.ty, &class)) {
            param.meets.push("self".to_owned());
        }
    }
}

/// Whether a list or dict of Python of type `ty` may be the object of type `changed`, or have it in it.
fn may_hold(ty: &Type, changed: &Type) -> bool {
    let inside = match ty {
        Type::Maybe(inner) => return **inner == *changed || may_hold(inner, changed),
        Type::List(item) => item,
        Type::Dict(_, value) => value,
        _ => return false,
    };
    ty == changed || **inside == *changed || may_hold(inside, changed)
}

/// How Python gives an argument.
fn way(param: &Param) -> Way {
    match (param.mode, &param.ty) {
        (Mode::Read, Type::Str) => Way::Text,
        (Mode::Read, Type::Maybe(inner)) if !inner.is_plain() => Way::Maybe,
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
        Type::Maybe(inner) => format!("Option<{}>", outside(inner)),
        ty => owned(ty),
    }
}
