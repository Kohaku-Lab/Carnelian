//! Functions: their heads and their bodies.

use crate::check::checker::{Checker, Head, Local};
use crate::check::sharing::Owner;
use crate::program::{Function, Stmt};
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
            is_class: false,
        }
    }

    /// A function with its body.
    pub fn function(&mut self, function: &tree::Function, head: Head) -> Function {
        // The parameters are the only names it begins with.
        self.gives = head.gives.clone();
        self.locals.clear();
        for param in &head.params {
            let local = Local { ty: param.ty.clone(), owner: Owner::Caller };
            self.locals.insert(param.name.clone(), local);
        }

        let body = self.block(&function.body);
        self.gives_something(function, &body);

        Function {
            name: function.name.text.clone(),
            params: head.params,
            gives: head.gives,
            body,
            span: function.name.span,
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
