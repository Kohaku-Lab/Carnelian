//! Function and method heads, with the bindings used by the body.

use std::collections::HashSet;

use crate::check::INIT;
use crate::form::declarations::file::File;
use crate::form::rust::{self, Helper};
use crate::form::words;
use crate::homes::{name_of, Home};
use crate::layout;
use crate::program::{self, is_public, Mode};
use crate::types::rust::{choose, has_upper, is_lower_type, RustKind};
use crate::types::{short, Type, TypeParam};

impl File<'_> {
    /// A named function, a method, or the maker of a class.
    pub fn function(&mut self, one: &program::Function, class: Option<&str>) -> rust::Function {
        let mut made = self.head(one, class);
        if class.is_none() && one.is_async && one.name == "main" {
            self.helpers.insert(Helper::BlockOn);
        }

        (self.body)(one, class, &mut made, &mut self.helpers, &mut self.shown);
        made
    }

    /// The decorators above a function, and what converts between their errors and its own.
    fn decorators(
        &self,
        one: &program::Function,
        params: &[rust::Param],
        error: Option<&str>,
    ) -> Vec<String> {
        one.decorators.iter().map(|(name, failure)| {
            let (Some(local), Some(other)) = (error, failure) else { return name.clone() };
            if local == other || !name.contains("::") {
                return name.clone();
            }
            let local_ty = callback(params, result(one, error).as_deref());
            let remote_ty = callback(params, result(one, Some(other)).as_deref());
            let args = (0..params.len()).map(|i| format!("a{i}")).collect::<Vec<_>>().join(", ");

            let history = self.program.needs.parse_history;
            let forward = self.errors.adapter(&one.name, other, false, history);
            let backward = self.errors.adapter(&one.name, other, true, history);
            format!("(|work: &{local_ty}| -> {local_ty} {{\n\
                let work = work.clone();\n\
                let input: {remote_ty} = std::rc::Rc::new(move |{args}| work({args}).map_err({forward}));\n\
                let output = {name}(&input);\n\
                std::rc::Rc::new(move |{args}| output({args}).map_err({backward}))\n\
            }})")
        }).collect()
    }

    /// The version of an async function that a group can cancel.
    pub fn cancellable(&mut self, one: &program::Function, class: Option<&str>) -> rust::Function {
        let mut made = self.head(one, class);
        made.name = format!("__crn_wait_{}", made.name.trim_start_matches("r#"));
        let result = made.gives.as_deref().unwrap_or("()");
        made.gives = Some(format!("Option<{result}>"));
        made.is_spare = true;
        made.raises = false;

        (self.body)(one, class, &mut made, &mut self.helpers, &mut self.shown);
        if self.program.cleanup.contains_key(&name_of(&one.name, class)) {
            made.params.push(rust::Param {
                name: "__crn_cleanup".into(),
                ty: "&std::cell::RefCell<Option<Box<dyn std::error::Error>>>".into(),
                mutable: false,
            });
        }

        made.params.push(rust::Param {
            name: "__crn_cancel".into(),
            ty: "&dyn Fn() -> bool".into(),
            mutable: false,
        });
        made
    }

    /// A signature without a body, also used for every kind of a class.
    pub fn head(&mut self, one: &program::Function, class: Option<&str>) -> rust::Function {
        let maker = one.name == INIT;
        let name = match class {
            Some(_) => layout::method_name(&one.name),
            None => layout::name(&one.name),
        };
        let error = self.errors.of(one, class);
        let gives = self.return_type(one, error);

        let borrowed = one.vars.first().is_some_and(|var| var.is_view);
        let external = one.contract.as_deref().is_some_and(|name| name.starts_with("::"));
        let receiver = one.receiver.filter(|_| !maker).map(|mode| match mode {
            Mode::Mutable if borrowed || external || self.is_error(class) => "&mut self",
            _ => "&self",
        });

        let params = parameters(self.program, one, class);
        let internal = crate::stdlib::internal_entry(self.path, &one.name);

        rust::Function {
            producer: None,
            python_only: false,
            wrapped: (!one.decorators.is_empty()).then(|| callback(&params, gives.as_deref())),
            is_async: one.is_async,
            decorators: self.decorators(one, &params, error),
            public: !one.is_local && (internal || maker || class.is_none() && is_public(&one.name)),
            name,
            written: match class {
                Some(class) => format!("{}.{}", short(class), one.name),
                None => one.worker_of.as_ref().unwrap_or(&one.name).clone(),
            },

            generics: self.bounds(one, class),
            apart: one.copied_types.iter().map(|s| layout::type_name(s)).collect(),
            is_spare: one.is_spare,
            doc: one.doc.clone(),

            receiver,
            params,
            anywhere: anywhere(self.program, one, class),
            gives,
            raises: !one.yields && !one.raises.is_empty(),
            is_replaced: false,

            is_test: one.is_test,
            has_upper: has_upper(&one.name) || one.vars.iter().any(|v| has_upper(&v.name)),
            has_lower_type: one.generics.iter().any(|t| is_lower_type(&t.name)),
            body: Vec::new(),
            span: one.span,
        }
    }

    /// Whether a class is an error: a value, which has no cell that could let it change.
    fn is_error(&self, class: Option<&str>) -> bool {
        let mut all = self.program.classes.iter().chain(&self.program.others);
        all.any(|of| of.is_error && Some(of.name.path.as_str()) == class)
    }

    /// The public result, including the factory's own name for shared iteration errors.
    fn return_type(&self, one: &program::Function, error: Option<&str>) -> Option<String> {
        match (&one.gives, error) {
            _ if one.exits => Some("!".to_owned()),
            (Type::Function(sig), _)
                if self.program.threaded_makers.values().any(|n| *n == one.name) =>
            {
                Some(layout::thread_callback(sig))
            }

            (Type::Iterator(sig), Some(name)) if one.yields => {
                let mut sig = sig.clone();
                sig.failure = Some(name.to_owned());
                Some(layout::stored(&Type::Iterator(sig)))
            }
            _ => result(one, error),
        }
    }

    /// The declared bounds and those required by the operations in the body.
    fn bounds(&mut self, one: &program::Function, class: Option<&str>) -> String {
        if one.raises.iter().any(|e| e == "ParseError") {
            self.helpers.insert(Helper::ParseError);
        }
        if let Some(record) = words::record_bound(self.path, class, &one.name, &mut self.helpers) {
            return record;
        }

        let name = name_of(&one.name, class);
        let retains = one.yields || self.program.needs.retained.contains(&name);
        let params = one.generics.iter().map(|arg| {
            if arg.can.text {
                words::Words::new(self.program, &mut self.helpers).need(Helper::ShownShared);
            }

            let mut ty = bound(arg, one.copied_types.contains(&arg.name));
            if retains {
                ty.push_str(if ty.contains(':') { " + 'static" } else { ": 'static" });
            }
            if self.program.thread_bounds.contains(&name) {
                ty.push_str(if ty.contains(':') { " + " } else { ": " });
                ty.push_str("std::marker::Send + std::marker::Sync");
            }
            ty
        });
        brackets(params)
    }
}

/// The type held by the wrapper of a decorated function.
fn callback(params: &[rust::Param], gives: Option<&str>) -> String {
    let args = params.iter().map(|p| p.ty.as_str()).collect::<Vec<_>>().join(", ");
    let result = gives.map_or(String::new(), |ty| format!(" -> {ty}"));
    format!("std::rc::Rc<dyn Fn({args}){result}>")
}

/// Fresh Rust names in the same order as the public parameters.
fn parameters(
    program: &program::Program,
    one: &program::Function,
    class: Option<&str>,
) -> Vec<rust::Param> {
    let mut taken: HashSet<_> =
        program.consts.iter().map(|one| layout::const_name(&one.name)).collect();
    let called = name_of(&one.name, class);
    let first = usize::from(one.receiver.is_some());

    one.params
        .iter()
        .enumerate()
        .map(|(at, arg)| {
            let name = choose(&arg.name, RustKind::Local, &taken);
            taken.insert(name.clone());

            let is_anywhere = !arg.is_view && program.takes_anywhere(&called, at + first, &arg.ty);
            let ty = if is_anywhere {
                layout::anywhere(&arg.ty)
            } else if program.cell_view(&called, at + first).is_some() {
                layout::cells(arg)
            } else {
                layout::parameter(arg)
            };
            rust::Param { mutable: false, name, ty }
        })
        .collect()
}

/// The object of a method that takes it wherever it stands. Its name comes with the lines.
fn anywhere(
    program: &program::Program,
    one: &program::Function,
    class: Option<&str>,
) -> Option<rust::Param> {
    let me = one.receiver.and(one.vars.first()).filter(|me| !me.is_view && one.name != INIT)?;
    let is_it = program.takes_anywhere(&name_of(&one.name, class), 0, &me.ty);
    let ty = layout::anywhere(&me.ty);
    is_it.then(|| rust::Param { mutable: false, name: String::new(), ty })
}

/// The type of what a function gives.
pub fn given(one: &program::Function) -> String {
    match &one.gives_own {
        Some(own) => layout::rust(own, Home::Own),
        None => layout::stored(&one.gives),
    }
}

/// The result, with the error type of this particular function.
fn result(one: &program::Function, error: Option<&str>) -> Option<String> {
    let value = if one.name == INIT { "Self".to_owned() } else { given(one) };

    match error {
        _ if one.yields => Some(value),
        Some(error) => Some(format!("Result<{value}, {error}>")),
        None if one.gives == Type::None && one.name != INIT => None,
        None => Some(value),
    }
}

/// Type arguments or bounds, omitting the brackets when empty.
pub(super) fn brackets(args: impl Iterator<Item = String>) -> String {
    let all = args.collect::<Vec<_>>().join(", ");
    match all.is_empty() {
        true => all,
        false => format!("<{all}>"),
    }
}

/// A type parameter and the traits its uses require.
pub(super) fn bound(arg: &TypeParam, copied: bool) -> String {
    let mut bounds = Vec::new();
    let can = arg.can;
    if !can.stays {
        bounds.push("Clone");
    }

    if copied {
        bounds.push("carnelian_std::Apart");
    }
    if can.key {
        bounds.extend(["Eq", "std::hash::Hash", "std::fmt::Debug"]);
    } else if can.equal && !can.order {
        bounds.push("PartialEq");
    }

    if can.order {
        bounds.push("PartialOrd");
    }
    if can.text {
        bounds.push("crn::Shown");
    }
    let traits = arg.traits.iter().map(|s| layout::type_name(s));

    let all = bounds.into_iter().map(str::to_owned).chain(traits).collect::<Vec<_>>();
    let name = layout::type_name(&arg.name);
    if all.is_empty() {
        name
    } else {
        format!("{name}: {}", all.join(" + "))
    }
}
