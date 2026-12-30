//! Enums as Python sees them, and what it knows from the bindings of other files.

use std::collections::BTreeSet;

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Binding, PyConst, PyEnum, PyFunction, PyNear, PyVariant, Way};
use crate::lower::names::{const_name, data_name, handle_name, name, type_name, variant_name};
use crate::lower::types::owned;
use crate::program::{by_steps, is_public, Const, Enum, Program};
use crate::types::Type;

impl Lowerer<'_> {
    /// An enum with its variants and methods.
    pub fn python_enum(&mut self, one: &Enum, program: &Program) -> PyEnum {
        let variants = one.variants.iter().map(|variant| {
            let fields = variant.parts.iter();
            PyVariant {
                name: variant_name(&variant.name),
                python: variant.name.clone(),
                fields: fields.map(|part| self.python_param(part, Way::Value, false)).collect(),
                is_inside: variant.parts.iter().map(|part| part.ty == one.ty).collect(),
                span: variant.span,
            }
        });
        let variants = variants.collect();

        let methods = one.methods.iter().filter(|method| is_public(&method.name));
        let mut methods: Vec<PyFunction> =
            methods.map(|method| self.python_function(method, Some(&one.name))).collect();
        methods.extend(self.python_given(&one.name, &one.kept, &one.methods, program));

        let local = self.thread_local(&one.ty);
        if local {
            for method in &mut methods {
                method.local = method.method_kind == crate::program::MethodKind::Instance;
                method.releases = false;
            }
        }

        PyEnum {
            local,
            name: type_name(&one.name),
            python: one.name.clone(),
            doc: one.doc.clone(),
            is_key: one.ty.is_key(),
            consts: python_consts(&type_name(&one.name), &one.consts),
            variants,
            methods,
            span: one.span,
        }
    }
}

/// Public class or enum constants as Python sees them.
pub fn python_consts(owner: &str, all: &[Const]) -> Vec<PyConst> {
    all.iter().filter(|one| is_public(&one.name)).map(|one| python_const(owner, one)).collect()
}

/// One class or enum constant as a PyO3 expression returning `PyResult<Py<PyAny>>`.
fn python_const(owner: &str, one: &Const) -> PyConst {
    let ty = &one.value.ty;
    let member = if one.value.is_static_value() {
        const_name(&one.name)
    } else {
        format!("{}()", name(&one.name.to_lowercase()))
    };
    let value = format!("super::{owner}::{member}");
    let rust_expr = match ty {
        Type::Str => format!("Ok(pyo3::types::PyString::new(py, {value}).into_any().unbind())"),
        Type::Bytes => format!("Ok(pyo3::types::PyBytes::new(py, {value}).into_any().unbind())"),
        _ => format!("{value}.to_python(py, crn::Owns::Nothing)"),
    };

    PyConst { python: one.name.clone(), rust_expr, ty: ty.clone(), span: one.span }
}

/// The types of other files that this one may show to Python.
pub fn from_near(program: &Program) -> Vec<PyNear> {
    let classes = program.others.iter().filter(|one| one.is_python);
    let classes = classes.map(|one| (handle_name(&one.name), one.is_error));
    let enums = program.other_enums.iter().filter(|one| one.is_python);

    let all = classes.chain(enums.map(|one| (type_name(&one.name), false)));
    let made = all.filter_map(|(name, is_error)| {
        let rust = format!("super::{name}");
        let (file, _) = rust.rsplit_once("::")?;
        Some(PyNear { binding: format!("{file}::python"), rust, is_error })
    });
    made.collect()
}

/// The traits of the types that Python sees, from inside of the binding.
pub fn uses(program: &Program) -> Vec<String> {
    let classes = program.classes.iter().filter(|one| one.is_python).map(|one| &one.kept);
    let enums = program.enums.iter().filter(|one| one.is_python).map(|one| &one.kept);
    let all: BTreeSet<String> = classes.chain(enums).flatten().map(|of| type_name(of)).collect();
    all.into_iter().map(|of| format!("super::{of}")).collect()
}

/// Distinct types in the interface, including other files and nested collections.
pub fn scalars(binding: &Binding) -> Vec<String> {
    let mut seen = BTreeSet::new();
    for ty in binding.types() {
        ty.mapped(&mut |one| {
            if matches!(one, Type::Distinct(..)) {
                seen.insert(outside(&one));
            }
            one
        });
    }
    seen.into_iter().collect()
}

/// The Rust type of a value, seen from a module inside of the file.
pub fn outside(ty: &Type) -> String {
    let ty_name = in_python(ty);
    if by_steps() && matches!(ty, Type::List(_) | Type::Dict(..) | Type::Set(_)) {
        return format!("std::rc::Rc<std::cell::RefCell<{ty_name}>>");
    }
    ty_name
}

/// The value inside the outer handle, keeping the representation of its contents.
pub fn in_python(ty: &Type) -> String {
    match ty {
        Type::List(item) => format!("Vec<{}>", outside(item)),
        Type::Set(item) => format!("carnelian_std::Set<{}>", outside(item)),
        Type::Dict(key, value) => {
            format!("carnelian_std::Dict<{}, {}>", outside(key), outside(value))
        }
        Type::Tuple(parts) => {
            let parts: String = parts.iter().map(|part| outside(part) + ",").collect();
            format!("({parts})")
        }

        Type::Maybe(inner) => format!("Option<{}>", outside(inner)),
        Type::Class(name, _) => format!("super::{}", handle_name(name)),
        Type::Own(inner) => match inner.as_ref() {
            Type::Class(name, _) => format!("super::{}", data_name(name)),
            _ => in_python(inner),
        },
        ty => match ty.key() {
            Some(name) => format!("super::{}", type_name(name)),
            None => owned(ty),
        },
    }
}
