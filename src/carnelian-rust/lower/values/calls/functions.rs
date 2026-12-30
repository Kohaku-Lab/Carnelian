//! Functions, classes and methods of the program.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Stmt};
use crate::lower::names::{field_name, method_name, name, path, type_name};
use crate::lower::types::owned;
use crate::lower::values::{sized, Rep};
use crate::program::{self, ExprKind};
use crate::types::{is_of_project, Type};

impl Lowerer<'_> {
    /// A call of a function or a method of the program, as Rust gives it.
    pub fn call_itself(&mut self, value: &program::Expr) -> Expr {
        let made = self.call_expression(value);
        let waits = match &value.kind {
            ExprKind::Call { is_async, .. } | ExprKind::CallMethod { is_async, .. } => *is_async,
            ExprKind::CallStatic(call) => call.is_async,
            _ => false,
        };
        if waits {
            made.awaited()
        } else {
            made
        }
    }

    /// The call before waiting for its result.
    fn call_expression(&mut self, value: &program::Expr) -> Expr {
        match &value.kind {
            ExprKind::Call { function, types, is_told, args, .. } => {
                let types = match (&value.ty, function.ends_with("::new")) {
                    (Type::Class(_, args), true) => args,
                    _ if *is_told && !has_loose_number(types, args) => &Vec::new(),
                    _ => types,
                };
                self.call(function, types, args)
            }

            ExprKind::CallStatic(one) => {
                let (lines, args) = self.arguments(None, &one.args);
                let class_types = in_brackets(&one.class_types);
                let types = in_brackets(&one.types);
                let function = format!(
                    "{}{class_types}::{}{types}",
                    type_name(&one.class),
                    method_name(&one.name)
                );
                block(lines, Expr::Call { function, args })
            }

            ExprKind::CallMethod { class, name, of, changes, types, args, .. } => {
                let types = in_brackets(types);
                if let Some(contract) = self.far_trait(class, name) {
                    let function = format!("{contract}::{}{types}", method_name(name));
                    return self.call_far(function, of, *changes, args);
                }
                self.brings(&of.ty, name);
                let method = format!("{}{types}", method_name(name));
                self.call_method(&method, of, *changes, args)
            }
            _ => self.plain(value),
        }
    }

    /// `function(args)`.
    /// `types` are its open ones, where the arguments do not tell.
    pub fn call(&mut self, function: &str, types: &[Type], args: &[program::Expr]) -> Expr {
        let (lines, args) = self.arguments(None, args);

        let types = in_brackets(types);
        let function = match function.strip_suffix("::new") {
            Some(class) => format!("{}{types}::new", type_name(class)),
            None => format!("{}{types}", path(function, name)),
        };
        block(lines, Expr::Call { function, args })
    }

    /// `of.method(args)`.
    pub fn call_method(
        &mut self,
        method: &str,
        of: &program::Expr,
        changes: bool,
        args: &[program::Expr],
    ) -> Expr {
        let (lines, args) = self.arguments(changes.then_some(of), args);

        let of = match changes {
            true => self.place(of).expr,
            // A trait of the program is there for the whole text, and not for a part of one.
            false if matches!(of.ty, Type::Str | Type::Bytes) => {
                let made = self.value(of);
                match made.rep {
                    Rep::Slice => self.owned(of),
                    _ => made.expr,
                }
            }

            false => match self.plain(of) {
                Expr::Deref(inner) => *inner,
                of => of,
            },
        };
        block(lines, of.method(method, args))
    }

    /// `class(args)`. The class itself gives the values at the places `left_out`.
    pub fn make(
        &mut self,
        class: &str,
        ty: &Type,
        left_out: &[usize],
        args: &[program::Expr],
    ) -> Expr {
        let types = match ty {
            Type::Class(_, types) => in_brackets(types),
            _ => String::new(),
        };
        let of = format!("{}{types}", type_name(class));

        // The Rust of the project says nothing about how one is made, so its fields are given.
        let is_of_rust = is_of_project(class);
        let (new, hidden) = match self.hidden.get(class) {
            Some(None) => ("__from_fields", Vec::new()),
            Some(Some(hidden)) => ("new", hidden.clone()),
            None => ("new", Vec::new()),
        };
        let names = self.field_names.get(class).cloned().unwrap_or_default();

        if !is_of_rust && hidden.iter().all(|at| left_out.contains(at)) {
            let args = args
                .iter()
                .enumerate()
                .filter(|(at, _)| !hidden.contains(at))
                .map(|(at, one)| {
                    let is_boxed =
                        names.get(at).is_some_and(|field| self.field_is_boxed(class, field));
                    self.box_arg(one, is_boxed)
                })
                .collect();

            return Expr::Call { function: format!("{of}::{new}"), args };
        }

        // `new` does not take what stays in the file, and this is that file.
        let is_error = self.errors.contains(class);
        let fields = names.iter().zip(args).map(|(field, arg)| {
            let is_boxed = self.field_is_boxed(class, field);
            (field_name(field, is_error), self.box_arg(arg, is_boxed))
        });
        Expr::Record { name: of, fields: fields.collect() }
    }

    /// The trait of a method that a type gets which is not of this file, if it is one of these.
    pub fn far_trait(&self, class: &str, method: &str) -> Option<String> {
        if !class.starts_with("::") {
            return None;
        }
        self.far.get(&(class.to_owned(), method.to_owned())).cloned()
    }

    /// `Trait::method(&of, args)`, which says whose method it is. Rust may have one with that name.
    pub fn call_far(
        &mut self,
        function: String,
        of: &program::Expr,
        changes: bool,
        args: &[program::Expr],
    ) -> Expr {
        let (lines, args) = self.arguments(changes.then_some(of), args);
        let of = match (changes, &of.kind) {
            (true, _) => self.lend(of),
            (_, program::ExprKind::Int(number)) => sized(Expr::Int(*number)).borrow(),
            _ => self.opened(of, false),
        };

        block(lines, Expr::Call { function, args: [vec![of], args].concat() })
    }

    /// Notes the trait of another file that a method of a type belongs to. Rust has to know it to call it.
    pub fn brings(&mut self, of: &Type, method: &str) {
        let name = match of {
            Type::Class(name, _) => name,
            Type::Enum(one) => &one.name,
            _ => return,
        };
        if let Some(one) = self.brought.get(&(name.clone(), method.to_owned())) {
            self.uses.insert(type_name(one));
        }
    }
}

/// `::<i64>`, or nothing.
pub fn in_brackets(types: &[Type]) -> String {
    if types.is_empty() {
        return String::new();
    }
    let types: Vec<String> = types.iter().map(owned).collect();
    format!("::<{}>", types.join(", "))
}

/// `{ lines value }`, or the value alone.
pub fn block(body: Vec<Stmt>, value: Expr) -> Expr {
    match body.is_empty() {
        true => value,
        false => Expr::Block { body, value: Box::new(value) },
    }
}

/// Whether one of these numbers would get a size of its own, where an open type is all that Rust knows.
fn has_loose_number(types: &[Type], args: &[program::Expr]) -> bool {
    let mut is_there = false;
    for arg in args {
        arg.walk(&mut |one| is_there |= matches!(one.kind, ExprKind::Int(_)));
    }
    is_there && types.iter().any(|ty| ty.has(&|one| *one == Type::Int))
}
