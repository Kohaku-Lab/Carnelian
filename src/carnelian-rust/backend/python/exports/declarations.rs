//! Python classes, variants and functions visible from a checked file.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use crate::backend::python::enums::class_of;
use crate::backend::python::exports::names::{constants, imported, scalars, traits};
use crate::backend::python::handed;
use crate::form::declarations::Errors;
use crate::form::module_with_defaults;
use crate::form::rust::{
    Binding, Expr, Helper, Module, OnPlace, Placing, PyClass, PyEnum, PyFunction, PyVariant, Way,
};
use crate::layout;
use crate::program::{is_public, Class, Enum, Function, Program};
use crate::source::SourceFile;
use crate::stdlib::python_exception;
use crate::types::rust::{camel_name, is_lower_type, snake_name};
use crate::types::{short, Type};

/// A Rust module with its Python exports, if any.
pub fn module(program: &Program, file: &SourceFile, stands_alone: bool) -> Module {
    let (mut made, defaults) = module_with_defaults(program, file, stands_alone);
    let detached = made.detached.as_ref().map(|one| one.names()).unwrap_or_default();
    made.python = exports(program, &made, &defaults, &detached);
    made
}

/// The bindings and stubs for the exports of a checked module.
pub fn exports(
    program: &Program,
    module: &Module,
    defaults: &BTreeMap<usize, Expr>,
    detached: &BTreeMap<String, bool>,
) -> Option<Binding> {
    let classes = program.classes.iter().filter(|c| c.is_python);
    let enums = program.enums.iter().filter(|e| e.is_python);
    let functions = program.functions.iter().filter(|f| f.is_python);
    let is_hidden = classes.clone().next().is_none()
        && enums.clone().next().is_none()
        && functions.clone().next().is_none();
    if is_hidden && !program.known_errors.is_asked {
        return None;
    }

    let file = Interface { program, errors: Errors::new(program), defaults, detached };
    let library_errors = program
        .others
        .iter()
        .filter(|e| e.is_error)
        .filter_map(|e| python_exception(&e.name).map(|kind| (file.class(e), kind)));
    let errors = classes.clone().filter(|c| c.is_error).map(|c| file.class(c));
    let classes = classes.filter(|c| !c.is_error).map(|c| file.class(c));

    let mut binding = Binding {
        is_hidden,
        known_errors: program.known_errors.clone(),
        contexts: program.needs.contexts,
        parse_history: program.needs.parse_history,
        classes: classes.collect(),
        errors: errors.collect(),
        library_errors: library_errors.collect(),
        enums: enums.map(|e| file.enumeration(e)).collect(),
        functions: functions.map(|f| file.function(f, None)).collect(),

        near: if is_hidden { Vec::new() } else { imported(program) },
        has_own_fields: !is_hidden && has_own_fields(program),
        uses: traits(program),
        distinct: Vec::new(),
        reads_numbers: module.helpers.contains(&Helper::ParseError),
        traceback: None,
    };

    binding.distinct = scalars(&binding);
    named(&mut binding);
    Some(binding)
}

/// Names what PyO3 makes of the errors and functions. It puts nothing above them, so that each has a name as Rust writes
/// them, which nothing else in the module `python` has.
fn named(binding: &mut Binding) {
    let classes = binding.classes.iter().chain(&binding.errors).map(|one| one.name.clone());
    let functions = binding.functions.iter().map(|one| one.name.clone());
    let enums = binding.enums.iter().map(|one| one.name.clone());
    let mut taken: HashSet<String> = classes.chain(functions).chain(enums).collect();
    for one in &binding.enums {
        taken.extend(one.variants.iter().map(|variant| class_of(one, variant)));
    }

    // It declares `new_err<A>` beside an exception.
    for one in binding.errors.iter_mut() {
        if one.name == "A" || is_lower_type(&one.name) {
            one.exception = format!("Crn{}", camel_name(&one.name));
            while !taken.insert(one.exception.clone()) {
                one.exception.push('X');
            }
        }
    }

    for one in &mut binding.functions {
        one.wrapper = format!("call_{}", snake_name(&one.name));
        while !taken.insert(one.wrapper.clone()) {
            one.wrapper.push('_');
        }
    }
}

/// Whether something stands right inside of the objects of a class that Python has.
fn has_own_fields(program: &Program) -> bool {
    let mut classes = program.classes.iter().chain(&program.others).filter(|one| one.is_python);
    classes.any(|one| program.is_rooted(one))
}

/// The declarations needed by all the exports of a module.
pub(super) struct Interface<'a> {
    pub(super) program: &'a Program,
    pub errors: Errors,
    pub defaults: &'a BTreeMap<usize, Expr>,
    pub detached: &'a BTreeMap<String, bool>,
}

impl Interface<'_> {
    /// Public methods, including the defaults supplied by the declared traits.
    fn methods(
        &self,
        owner: &str,
        own: &[Function],
        kept: &BTreeSet<String>,
        handles: bool,
    ) -> Vec<PyFunction> {
        let visible = |f: &&Function| {
            is_public(&f.name) || f.name.starts_with("__") && f.name.ends_with("__")
        };
        let mut methods: Vec<_> =
            own.iter().filter(visible).map(|f| self.function(f, Some(owner))).collect();

        for contract in self.program.traits.iter().filter(|t| kept.contains(&t.name)) {
            let given = contract
                .methods
                .iter()
                .filter(|f| is_public(&f.name) && !own.iter().any(|method| method.name == f.name));
            methods.extend(given.map(|f| self.function(f, Some(&contract.name))));
        }
        for method in &mut methods {
            method.on_handle = handles && method.method_kind.on_instance();
        }
        methods
    }

    /// The methods of a class, each with the way to its object.
    fn class_methods(&self, one: &Class) -> Vec<PyFunction> {
        let mut methods = self.methods(&one.name, &one.methods, &one.kept, true);
        if !self.program.needs.hands_over(short(&one.name)) {
            return methods;
        }

        let ty = Type::Class(one.name.clone(), Vec::new());
        for method in methods.iter_mut().filter(|method| method.on_handle) {
            let called = format!("{}.{}", one.name, method.name);
            let is_anywhere = self.program.takes_anywhere(&called, 0, &ty);
            method.on_place = Some(match is_anywhere {
                true => OnPlace::Anywhere(layout::data_name(&one.name)),
                false => OnPlace::Handle(handed::kind(self.program.is_rooted(one)).0),
            });
        }
        methods
    }

    /// A Python class or exception, with a constructor when the source defines one.
    fn class(&self, one: &Class) -> PyClass {
        let name = layout::handle_name(&one.name);
        let maker = one.maker.as_ref().map(|f| PyFunction {
            rust: format!("{name}::new"),
            ..self.function(f, Some(&one.name))
        });

        let fields = one.fields.iter().map(|f| {
            let is_own = !one.is_error && matches!(f.ty, Type::Own(_));
            let way = if is_own { Way::Placed(Placing::Take) } else { Way::Value };
            let mut field = self.parameter(f, way);
            field.name = layout::field_name(&f.name);
            field.is_public = is_public(&f.name);
            field.is_hidden = !one.is_error && f.is_hidden();
            field
        });

        let (methods, consts) = if one.is_error {
            (Vec::new(), Vec::new())
        } else {
            (self.class_methods(one), constants(&name, &one.consts))
        };

        let is_open = self.program.parents.contains(&one.name.path);
        PyClass {
            exception: name.clone(),
            name,
            data: layout::data_name(&one.name),
            exact: is_open.then(|| layout::exact_name(&one.name)),
            base: self.exception_above(one),
            is_open_error: self.program.open_errors.contains(&one.name.path),

            python: one.name.path.clone(),
            doc: one.doc.clone(),
            consts,
            fields: fields.collect(),
            maker,

            is_equal: one.is_equal,
            owns_parts: self.program.is_rooted(one),
            is_handed: !one.is_error && self.program.needs.hands_over(short(&one.name)),
            methods,
            span: one.span,
        }
    }

    /// The exception that the one for this error is a kind of, if that is one of the program.
    fn exception_above(&self, one: &Class) -> Option<(String, String)> {
        if let Some(above) = one.above {
            return Some((format!("pyo3::exceptions::Py{above}"), above.to_owned()));
        }
        let parent = one.parent.as_ref().filter(|_| one.is_error)?;
        let mut all = self.program.classes.iter().chain(&self.program.others);
        let above = all.find(|class| class.name.path == *parent && class.is_python)?;

        let ty = layout::data_name(&above.name);
        let path = match ty.rsplit_once("::") {
            Some((file, name)) => format!("super::{file}::python::{name}"),
            None => ty,
        };
        Some((path, short(&above.name).to_owned()))
    }

    /// An enum and the Python subclasses for its variants.
    fn enumeration(&self, one: &Enum) -> PyEnum {
        let name = layout::type_name(&one.name);
        let variants = one.variants.iter().map(|v| PyVariant {
            name: layout::variant_name(&v.name),
            python: v.name.clone(),
            fields: v.parts.iter().map(|part| self.parameter(part, Way::Value)).collect(),
            is_inside: v.parts.iter().map(|part| part.ty == one.ty).collect(),
            span: v.span,
        });

        PyEnum {
            consts: constants(&name, &one.consts),
            name,
            python: one.name.clone(),
            doc: one.doc.clone(),
            is_key: one.ty.is_key(),
            is_deep: self.program.goes_deep(&one.name),
            variants: variants.collect(),
            methods: self.methods(&one.name, &one.methods, &one.kept, false),
            span: one.span,
        }
    }
}
