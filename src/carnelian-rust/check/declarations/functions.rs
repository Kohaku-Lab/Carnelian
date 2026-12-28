//! Functions: their heads and their bodies.

use crate::check::checker::{Checker, Head};
use crate::check::sharing::Owner;
use crate::program::{Function, Role, Stmt};
use crate::syntax::tree;
use crate::syntax::write_param;
use crate::types::Type;

impl Checker {
    /// What a function takes and gives.
    pub fn function_head(&mut self, function: &tree::Function) -> Head {
        let gives = match &function.gives {
            Some(written) => self.type_of(written),
            None => Type::None,
        };

        Head {
            params: self.params(&function.params, "parameters"),
            written: function.params.iter().map(write_param).collect(),
            gives,
            raises: self.raised(&function.raises),
            is_class: false,
            is_error: false,
        }
    }

    /// A function with its body.
    pub fn function(&mut self, function: &tree::Function, head: Head) -> Function {
        self.gives = head.gives.clone();
        self.raises = head.raises.clone();
        self.open_function(function, &head);

        let body = self.block(&function.body);
        self.gives_something(function, &body);

        Function {
            name: function.name.text.clone(),
            params: head.params,
            vars: std::mem::take(&mut self.vars),
            gives: head.gives,
            raises: head.raises,
            body,
            span: function.name.span,
        }
    }

    /// Takes the parameters as the only names.
    fn open_function(&mut self, function: &tree::Function, head: &Head) {
        self.vars.clear();
        self.owners.clear();
        self.names.clear();

        for (param, written) in head.params.iter().zip(&function.params) {
            let (name, ty) = (&param.name, param.ty.clone());
            let var = self.variable(name, ty, Role::Param, Owner::of_the_caller());
            self.name_var(name, var, written.name.span);
        }
    }

    /// Checks that a function cannot end without the value it promises.
    fn gives_something(&mut self, function: &tree::Function, body: &[Stmt]) {
        if self.gives.takes(&Type::None) || body.iter().any(Stmt::ends_block) {
            return;
        }

        let name = &function.name;
        let message = format!("`{}` can end without giving {}", name.text, self.gives);
        self.wrong_type(name.span, message, "give it on the last line", "return ...".to_owned());
    }
}
