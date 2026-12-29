//! Functions, classes and methods of the program.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Stmt};
use crate::lower::names::{method_name, name, path, type_name};
use crate::lower::types::owned;
use crate::lower::values::sized;
use crate::program;
use crate::types::Type;

impl Lowerer<'_> {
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
            false => match self.plain(of) {
                Expr::Deref(inner) => *inner,
                of => of,
            },
        };
        block(lines, of.method(&method_name(method), args))
    }

    /// `class(args)`.
    pub fn make(&mut self, class: &str, ty: &Type, args: &[program::Expr]) -> Expr {
        let args = args.iter().map(|one| self.owned(one)).collect();
        let types = match ty {
            Type::Class(_, types) => in_brackets(types),
            _ => String::new(),
        };
        Expr::Call { function: format!("{}{types}::new", type_name(class)), args }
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
        contract: &str,
        method: &str,
        of: &program::Expr,
        changes: bool,
        args: &[program::Expr],
    ) -> Expr {
        let (lines, args) = self.arguments(changes.then_some(of), args);
        let of = match (changes, &of.kind) {
            (true, _) => self.lend(of),
            (_, program::ExprKind::Int(number)) => sized(Expr::Int(*number)).borrow(),
            _ => self.opened(of),
        };

        let function = format!("{contract}::{}", method_name(method));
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
fn in_brackets(types: &[Type]) -> String {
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
