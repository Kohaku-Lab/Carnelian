//! The functions of a module: first what each takes and gives, then what is in them.

use crate::check::checker::{Checker, Head};
use crate::diagnostics::{Diagnostic, Kind};
use crate::program::{Function, Param, Program, Stmt};
use crate::syntax::tree;
use crate::types::Type;

/// The program of a tree, and everything that is wrong with it. It is whole only when nothing is.
pub fn check(module: &tree::Module) -> (Program, Vec<Diagnostic>) {
    let mut checker = Checker::new();

    // What a call can find.
    let heads: Vec<Head> = module.functions.iter().map(|one| checker.head(one)).collect();

    // What is in the functions.
    let functions = module
        .functions
        .iter()
        .zip(heads)
        .map(|(function, head)| checker.function(function, head))
        .collect();

    checker.found.sort_by_key(|one| one.span.start);
    (Program { functions }, checker.found)
}

impl Checker {
    /// What a function takes and gives. Where two have one name, a call means the first.
    fn head(&mut self, function: &tree::Function) -> Head {
        let params = function.params.iter().map(|one| self.param(one)).collect();
        let gives = match &function.gives {
            Some(written) => self.type_of(written),
            None => Type::None,
        };
        let head = Head { params, gives };

        let name = &function.name;
        if self.heads.contains_key(&name.text) {
            let message = format!("there are two functions `{}`", name.text);
            self.wrong(Kind::Name, name.span, message);
        } else {
            self.heads.insert(name.text.clone(), head.clone());
        }

        head
    }

    /// A parameter with its type.
    fn param(&mut self, param: &tree::Param) -> Param {
        Param { name: param.name.text.clone(), ty: self.type_of(&param.ty) }
    }

    /// The type that was written.
    fn type_of(&mut self, written: &tree::TypeName) -> Type {
        let name = &written.name;

        Type::named(&name.text).unwrap_or_else(|| {
            let message = format!("there is no type `{}`", name.text);
            self.unknown(name.span, message, &name.text, Type::NAMES.into_iter());
            Type::Broken
        })
    }

    /// A function with its body.
    fn function(&mut self, function: &tree::Function, head: Head) -> Function {
        self.open_function(function, &head);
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

    /// Takes the parameters as the only known names.
    fn open_function(&mut self, function: &tree::Function, head: &Head) {
        self.gives = head.gives.clone();
        self.locals.clear();

        for (param, written) in head.params.iter().zip(&function.params) {
            let before = self.locals.insert(param.name.clone(), param.ty.clone());
            if before.is_some() {
                let message = format!("there are two parameters `{}`", param.name);
                self.wrong(Kind::Name, written.name.span, message);
            }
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
