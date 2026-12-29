//! Functions and their parameters.

use crate::diagnostics::{Diagnostic, Kind as Wrong};
use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::tree::{Function, Mode, Name, Param, Receiver, TypeForm, TypeName};

impl Parser {
    /// Reads a function behind its `def`. `marks` stand above it.
    pub fn function(&mut self, marks: Vec<Name>) -> Parsed<Function> {
        let head = self.function_head(marks, |parser| parser.param("the parameter"))?;
        self.function_body(head)
    }

    /// Reads a function that stands in another one, whose parameters may leave out their types.
    pub fn inner_function(&mut self) -> Parsed<Function> {
        let head = self.function_head(Vec::new(), Self::inner_param)?;
        self.function_body(head)
    }

    /// Reads a function up to the `:` behind its first line. `param` reads one parameter.
    pub fn function_head(
        &mut self,
        marks: Vec<Name>,
        param: impl FnMut(&mut Self) -> Parsed<Param>,
    ) -> Parsed<Function> {
        let name = self.name("the function")?;
        let generics = self.generics()?;

        self.need("(", "after the name of the function")?;
        let receiver = self.receiver();
        let params = self.list(")", param)?;
        self.need(")", "after the parameters")?;

        let gives = match self.eat_mark("->") {
            true => Some(self.type_name()?),
            false => None,
        };

        let mut raises = Vec::new();
        if self.eat_word("raises") {
            raises = self.list(":", |parser| parser.name("the error"))?;
        }

        let (doc, body) = (None, Vec::new());

        Ok(Function {
            marks,
            releases: None,
            name,
            generics,
            receiver,
            params,
            gives,
            raises,
            doc,
            body,

            contract: None,
            gives_itself: false,
            is_added: false,
            is_copy: false,
        })
    }

    /// Reads the lines of a function behind its `head`.
    pub fn function_body(&mut self, head: Function) -> Parsed<Function> {
        self.begin_block("the function")?;
        let doc = self.doc()?;

        let body = match self.rust()? {
            Some(rust) => vec![rust],
            None => self.lines(Self::statement),
        };
        Ok(Function { doc, body, ..head })
    }

    /// Reads a parameter that may leave out its type.
    fn inner_param(&mut self) -> Parsed<Param> {
        let start = self.at;
        let mode = self.mode();
        let name = self.name("the parameter")?;
        if self.is_mark(":") {
            self.at = start;
            return self.param("the parameter");
        }

        let ty = TypeName {
            form: TypeForm::LeftOut,
            name: name.clone(),
            args: Vec::new(),
            or_none: false,
        };
        Ok(Param { mode, name, ty, default: None })
    }

    /// Reads `self` or `mutable self` and the comma behind it, if one stands here.
    fn receiver(&mut self) -> Option<Receiver> {
        let start = self.at;
        let mode = self.mode();

        if !self.eat_word("self") {
            self.at = start;
            return None;
        }

        let span = self.tokens[start].span.to(self.behind());
        self.eat_mark(",");
        Some(Receiver { mode, span })
    }

    /// Reads `mutable` or `take`, if one stands here.
    fn mode(&mut self) -> Mode {
        if self.eat_word("mutable") {
            Mode::Mutable
        } else if self.eat_word("take") {
            Mode::Take
        } else {
            Mode::Read
        }
    }

    /// Reads `name: type` or `name: type = default`. `what` is what it declares.
    pub fn param(&mut self, what: &str) -> Parsed<Param> {
        let mode = self.mode();
        let name = self.name(what)?;

        if !self.eat_mark(":") {
            let message = format!("{what} `{}` has no type", name.text);
            let wrong = Diagnostic::new(Wrong::Syntax, name.span, message);
            return self.fail(wrong.or("say what it is", format!("{}: int", name.text)));
        }
        let ty = self.type_name()?;

        let default = match self.eat_mark("=") {
            true => Some(self.value()?),
            false => None,
        };
        Ok(Param { mode, name, ty, default })
    }
}
