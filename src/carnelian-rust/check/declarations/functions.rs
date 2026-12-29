//! Functions: their heads and their bodies.

use crate::check::checker::{Checker, Head};
use crate::check::declarations::python::PYTHON;
use crate::check::flow::{mentions, State};
use crate::diagnostics::Kind;
use crate::program::{Function, Keeps, Mode, Role, Stmt, VarId};
use crate::syntax::tree;
use crate::syntax::write_param;
use crate::types::Type;

impl Checker {
    /// How much of what the function at hand gives may be something that it was given.
    fn keeps(&self) -> Keeps {
        match (self.returning.contains(&self.at), self.keeping.contains(&self.at)) {
            (true, _) => Keeps::Itself,
            (_, true) => Keeps::Inside,
            _ => Keeps::Nothing,
        }
    }

    /// What a function takes and gives.
    pub fn function_head(&mut self, function: &tree::Function) -> Head {
        let gives = match &function.gives {
            Some(written) => {
                let gives = self.type_of(written);
                if gives.foreign().is_some() {
                    self.can_keep(&gives, written.name.span);
                }
                gives
            }
            None => Type::None,
        };

        Head {
            params: self.params(&function.params, "parameters"),
            receiver: None,
            written: function.params.iter().map(write_param).collect(),
            gives,
            raises: self.raised(&function.raises),
            is_class: false,
            is_error: false,
        }
    }

    /// A function with its body. A method belongs to `class`.
    pub fn function(
        &mut self,
        function: &tree::Function,
        head: Head,
        class: Option<&str>,
    ) -> Function {
        if let (None, Some(receiver)) = (class, &function.receiver) {
            self.wrong(Kind::Type, receiver.span, "only a method in a class has `self`");
        }

        self.at = (class.map(str::to_owned), function.name.text.clone());
        self.gives = head.gives.clone();
        self.raises = head.raises.clone();
        self.mentions = mentions(&function.body);
        self.apart.clear();

        // What is found out on the way can change what was read before.
        let found = self.found.len();
        let body = loop {
            self.found.truncate(found);
            self.again = false;

            let mut lines = self.open_function(function, &head, class);
            lines.extend(self.block(&function.body));
            if !self.again {
                break lines;
            }
        };
        self.gives_something(function, &body);
        self.need_no_copy(&body);

        Function {
            name: function.name.text.clone(),
            doc: function.doc.clone(),
            is_python: class.is_none() && function.marks.iter().any(|mark| mark.text == PYTHON),
            keeps: self.keeps(),

            receiver: head.receiver,
            params: head.params,
            vars: std::mem::take(&mut self.vars),
            gives: head.gives,
            raises: head.raises,
            body,
            span: function.name.span,
        }
    }

    /// Takes `self` and the parameters as the only names. Gives the lines for those that need a
    /// variable of their own.
    fn open_function(
        &mut self,
        function: &tree::Function,
        head: &Head,
        class: Option<&str>,
    ) -> Vec<Stmt> {
        self.vars.clear();
        self.names.clear();
        self.gone.clear();
        self.past.clear();
        self.aliases.clear();
        self.state = State::default();
        self.number_of_tries = 0;

        if let (Some(class), Some(mode)) = (class, head.receiver) {
            let name = tree::Name { text: "self".to_owned(), span: function.name.span };
            self.parameter(&name, self.own_type(class), Role::Me(mode), mode);
        }

        let mut lines = Vec::new();
        for (param, written) in head.params.iter().zip(&function.params) {
            let (name, mode) = (&written.name, param.mode);
            let var = self.parameter(name, param.ty.clone(), Role::Param(mode), mode);

            if self.apart.contains(&name.span.start) {
                let kind = self.own_copy(name, var);
                lines.push(Stmt { kind, span: name.span });
            }
        }
        lines
    }

    /// A variable for something that the function is given.
    fn parameter(&mut self, name: &tree::Name, ty: Type, role: Role, mode: Mode) -> VarId {
        let var = self.variable(&name.text, ty, role, name.span);
        self.given(var, mode);
        self.name_var(name, var);
        var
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
