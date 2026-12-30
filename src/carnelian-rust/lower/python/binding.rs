//! What Python may use of a program.

use std::collections::BTreeSet;

use crate::lower::declarations::Lowerer;
use crate::lower::errors::{case_name, full_name};
use crate::lower::forms::{
    Binding, Helper, Owns, PyClass, PyDefault, PyEnum, PyFunction, PyParam, Way,
};
use crate::lower::names::{field_name, method_name, name, type_name};
use crate::lower::python::defaults::{inside, shared_literal, shown, with_default};
use crate::lower::python::enums::{from_near, in_python, outside, python_consts, scalars, uses};
use crate::lower::values::kept;
use crate::program::{by_steps, is_public, Class, Function, Keeps, Mode, Param, Program};
use crate::stdlib::python_exception;
use crate::types::Type;

impl Lowerer<'_> {
    /// The binding of a program that has something for Python.
    pub fn python(&mut self, program: &Program) -> Option<Binding> {
        let classes = |lowerer: &mut Self, is_error: bool| -> Vec<PyClass> {
            let all = program.classes.iter();
            let shown = all.filter(|one| one.is_python && one.is_error == is_error);
            shown.map(|one| lowerer.python_class(one, program)).collect()
        };
        let (errors, classes) = (classes(self, true), classes(self, false));

        let functions = program.functions.iter().filter(|one| one.is_python);
        let functions: Vec<PyFunction> =
            functions.map(|one| self.python_function(one, None)).collect();

        let enums = program.enums.iter().filter(|one| one.is_python);
        let enums: Vec<PyEnum> = enums.map(|one| self.python_enum(one, program)).collect();

        let is_empty = classes.is_empty() && errors.is_empty() && functions.is_empty();
        let is_empty = is_empty && enums.is_empty();
        let reads_numbers = self.helpers.contains(&Helper::ParseError);
        if is_empty {
            return None;
        }

        let library_errors = program.others.iter().filter(|one| one.is_error).filter_map(|one| {
            let exception = python_exception(&one.name)?;
            Some((self.python_class(one, program), exception))
        });

        let mut binding = Binding {
            classes,
            enums,
            errors,
            library_errors: library_errors.collect(),
            functions,
            uses: uses(program),

            near: from_near(program),
            reads_numbers,
            traceback: None,
            distinct: Vec::new(),
        };
        binding.distinct = scalars(&binding);
        Some(binding)
    }

    /// A class. Python cannot call the methods of an error.
    fn python_class(&mut self, one: &Class, program: &Program) -> PyClass {
        let fields =
            one.fields.iter().map(|field| self.python_field(field, one.is_error)).collect();

        let maker = one.maker.as_ref().map(|maker| {
            let made = self.python_function(maker, None);
            let raises_as =
                self.raised_type(&full_name(&maker.name, Some(&one.name)), &maker.raises);
            PyFunction {
                rust: format!("{}::new", type_name(&one.name)),
                raises_as: raises_as.filter(|_| maker.raises.len() > 1),
                ..made
            }
        });

        let is_shown = |method: &&Function| {
            let is_special = method.name.starts_with("__") && method.name.ends_with("__");
            (is_public(&method.name) || is_special) && !one.is_error
        };
        let methods = one.methods.iter().filter(is_shown);
        let methods = methods.map(|method| {
            let made = self.python_function(method, Some(&one.name));
            PyFunction { releases: one.releases.unwrap_or(made.releases), ..made }
        });

        let mut methods: Vec<PyFunction> = methods.collect();
        if !one.is_error {
            methods.extend(self.python_given(&one.name, &one.kept, &one.methods, program));
        }

        if by_steps() {
            for method in &mut methods {
                method.local = method.method_kind == crate::program::MethodKind::Instance;
                method.releases = false;
            }
        }
        let consts = if one.is_error { Vec::new() } else { python_consts(&one.name, &one.consts) };

        PyClass {
            name: type_name(&one.name),
            python: one.name.clone(),
            doc: one.doc.clone(),
            consts,
            fields,
            maker,
            is_equal: one.is_equal,
            methods,
            span: one.span,
        }
    }

    /// Lowers one class field for Python, boxing recursive optional fields as `Option<Box<T>>`.
    fn python_field(&mut self, field: &Param, is_error: bool) -> PyParam {
        let mut param = self.python_param(field, Way::Value, false);
        param.name = field_name(&field.name, is_error);
        if field.boxed && !by_steps() {
            if let Some(inner) =
                param.rust.strip_prefix("Option<").and_then(|s| s.strip_suffix('>'))
            {
                param.rust = format!("Option<Box<{inner}>>");
            }
        }
        param.is_public = is_public(&field.name);
        param.is_hidden = !is_error && field.is_hidden();
        param
    }

    /// The methods that the type `of` has from its traits, without lines of its own for them.
    pub fn python_given(
        &mut self,
        of: &str,
        kept: &BTreeSet<String>,
        own: &[Function],
        program: &Program,
    ) -> Vec<PyFunction> {
        let mut made = Vec::new();
        for contract in program.traits.iter().filter(|one| kept.contains(&one.name)) {
            let is_own = |name: &str| own.iter().any(|method| method.name == name);

            let given = contract.methods.iter();
            for method in given.filter(|one| is_public(&one.name) && !is_own(&one.name)) {
                // Its errors have the type that the trait says.
                let full = full_name(&method.name, Some(&contract.name));
                let raised = self.raised_type(&full, &method.raises);
                let function = self.python_function(method, Some(of));
                let raises_as = raised.filter(|_| method.raises.len() > 1);
                made.push(PyFunction { raises_as, ..function });
            }
        }

        made
    }

    /// A function, or a method of `class`.
    pub fn python_function(&mut self, one: &Function, class: Option<&str>) -> PyFunction {
        let releases = one.releases.unwrap_or_else(|| class.is_none() && self.may_release(one));
        let params = one.params.iter().map(|param| self.python_param(param, way(param), releases));
        let mut params: Vec<PyParam> = params.collect();

        let itself = class.filter(|_| !by_steps() && one.receiver == Some(Mode::Mutable));
        meet(&mut params, itself);

        let is_several = one.raises.len() > 1;
        let raised = self.raised_type(&full_name(&one.name, class), &one.raises);

        // What it raises, and how much of its result is new.
        let raises = one.raises.iter().map(|error| case_name(error)).collect();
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
            method_kind: one.method_kind,
            local: false,
            changes: one.receiver == Some(Mode::Mutable),
            meets_itself,
            releases,
            gives_itself: one.gives_itself,
            params,

            gives: match class.filter(|_| one.gives_itself) {
                Some(class) => Type::Class(class.to_owned(), Vec::new()),
                None => one.gives.clone(),
            },
            returns_handle: by_steps()
                && !one.gives_own
                && matches!(one.gives, Type::List(_) | Type::Dict(..) | Type::Set(_)),
            gives_rust: if one.gives_own { in_python(&one.gives) } else { outside(&one.gives) },
            kept: one.lent.as_ref().filter(|_| !by_steps()).map(|lent| kept(&one.gives, lent)),
            owns,

            raises,
            raises_as: raised.filter(|_| is_several),
            span: one.span,
        }
    }

    /// A parameter that is given in this way.
    pub fn python_param(&mut self, one: &Param, way: Way, releases: bool) -> PyParam {
        let way = with_default(one, way);
        let shared = by_steps() && one.mode != Mode::Take && !releases;

        let default = one.default.as_ref().map(|default| PyDefault {
            value: match way {
                Way::Text => inside(self.read(&default.value)),
                _ if shared => shared_literal(inside(self.owned(&default.value))),
                _ => inside(self.box_arg(&default.value, one.boxed)),
            },
            written: shown(default),
        });

        PyParam {
            passing: one.passing,
            name: name(&one.name),
            written: one.name.clone(),
            ty: one.ty.clone(),
            rust: if shared { outside(&one.ty) } else { in_python(&one.ty) },
            is_view: by_steps() && one.is_view,

            way,
            default,
            meets: Vec::new(),
            is_public: true,
            is_hidden: false,
        }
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

        let class = itself.map(|name| Type::Class(name.to_owned(), Vec::new()));
        if class.is_some_and(|class| may_hold(&param.ty, &class)) {
            param.meets.push("self".to_owned());
        }
    }
}

/// Whether a list or dict of Python of type `ty` may be the object of type `changed`, or have it in it.
fn may_hold(ty: &Type, changed: &Type) -> bool {
    let inside = match ty {
        Type::Maybe(inner) => return **inner == *changed || may_hold(inner, changed),
        Type::Tuple(parts) => {
            return parts.iter().any(|part| part == changed || may_hold(part, changed));
        }
        Type::List(item) | Type::Set(item) => item,
        Type::Dict(_, value) => value,
        _ => return false,
    };
    ty == changed || **inside == *changed || may_hold(inside, changed)
}

/// How Python gives an argument.
pub fn way(param: &Param) -> Way {
    if by_steps()
        && matches!(param.ty, Type::Class(..) | Type::Maybe(_) | Type::Enum(_))
        && !param.ty.is_plain()
    {
        return Way::Look;
    }
    match (param.mode, &param.ty) {
        (Mode::Read, Type::Str) => Way::Text,
        (Mode::Read, Type::Maybe(inner)) if !inner.is_plain() => Way::Maybe,
        (Mode::Read, Type::Class(..)) => Way::Object,
        (Mode::Read, Type::Enum(_)) if !param.ty.is_plain() => Way::Object,
        (Mode::Read, ty) if !ty.is_plain() => Way::Look,

        (Mode::Mutable, Type::List(_)) => Way::ChangedList,
        (Mode::Mutable, Type::Dict(..)) => Way::ChangedDict,
        (Mode::Mutable, Type::Set(_)) => Way::ChangedSet,
        (Mode::Mutable, _) => Way::ChangedObject,
        _ => Way::Value,
    }
}
