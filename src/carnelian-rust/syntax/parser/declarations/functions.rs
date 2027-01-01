//! Functions and their parameters.

use crate::diagnostics::{Diagnostic, Kind as Wrong};
use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::token::Kind;
use crate::syntax::tree::{
    Function, MethodKind, Mode, Param, Passing, Receiver, TypeForm, TypeName,
};

impl Parser {
    /// Whether a declaration starts with `def` or `async`.
    pub fn starts_def(&self) -> bool {
        self.is_word("def") || self.is_word("async")
    }

    /// Eats `raise`, or reports `raises` once and keeps reading the error list.
    pub fn eat_raise(&mut self) -> bool {
        if self.eat_word("raise") {
            return true;
        }

        let span = self.here().span;
        if self.eat_word("raises") {
            let note =
                Diagnostic::new(Wrong::Syntax, span, "the errors of a function follow `raise`")
                    .or("write it so", "raise")
                    .same(span, "raise");
            self.found.push(note);
            return true;
        }
        false
    }

    /// Reads a function including its body.
    pub fn function(&mut self) -> Parsed<Function> {
        let head = self.function_head(|parser| parser.param("the parameter"))?;
        self.function_body(head)
    }

    /// Reads a function that stands in another one, whose parameters may leave out their types.
    pub fn inner_function(&mut self) -> Parsed<Function> {
        let head = self.function_head(Self::inner_param)?;
        self.function_body(head)
    }

    /// Reads a function up to the `:` behind its first line. `param` reads one parameter.
    pub fn function_head(
        &mut self,
        param: impl FnMut(&mut Self) -> Parsed<Param>,
    ) -> Parsed<Function> {
        let is_async = self.eat_word("async");
        if !self.eat_word("def") {
            return self.missing_def(is_async);
        }
        let name = self.name("the function")?;
        let generics = self.generics()?;

        self.need("(", "after the name of the function")?;
        let receiver = self.receiver();
        let params = self.parameters(")", param)?;
        self.need(")", "after the parameters")?;

        let (has_type, says_none) = self.result_arrow();
        let gives = match has_type {
            true => Some(self.result_type()?),
            false => None,
        };

        let raises = self.error_clause(true)?;

        Ok(Function {
            is_async,
            decorators: Vec::new(),
            exported: None,
            releases: None,

            name,
            generics,
            method_kind: MethodKind::Instance,
            receiver,
            params,
            gives,
            says_none,
            raises,
            end: self.behind(),
            doc: None,
            body: Vec::new(),

            contract: None,
            gives_itself: false,
            is_added: false,
            is_copy: false,
            above_of: None,
        })
    }

    /// Reports a missing `def` behind `async`, naming `async for` and `async with` directly.
    fn missing_def(&mut self, is_async: bool) -> Parsed<Function> {
        if is_async && self.is_word("for") {
            return self.fail_here("`async for` is not supported yet");
        }
        if is_async && self.is_word("with") {
            return self.fail_here("`async with` is not supported yet");
        }
        self.fail_here("write `async def` before the function name")
    }

    /// Reads parameters in order, marking all names behind `*` as keyword only.
    pub fn parameters(
        &mut self,
        end: &'static str,
        mut read: impl FnMut(&mut Self) -> Parsed<Param>,
    ) -> Parsed<Vec<Param>> {
        let mut named = false;
        let mut out = Vec::new();

        while !self.is_mark(end) {
            if self.is_mark("/") {
                let message = "`/` for positional-only parameters is not used";
                let wrong = Diagnostic::new(Wrong::Syntax, self.here().span, message);
                return self.fail(wrong.or("leave out `/`", "def f(a: int, b: int):"));
            }

            let passing = if self.eat_mark("**") {
                Passing::Options
            } else if self.eat_mark("*") {
                if named {
                    return self.fail_here("a function takes `*` only once; remove the second one");
                }

                named = true;
                self.after_star(end)?
            } else if named {
                Passing::Keyword
            } else {
                Passing::Either
            };

            let mut param = read(self)?;
            param.passing = passing;
            if passing.collects() && (param.default.is_some() || param.mode != Mode::Read) {
                return self.fail_here("a starred parameter needs no mode or default; write `*xs: int` or `**options: int`");
            }

            out.push(param);
            if !self.eat_mark(",") {
                break;
            }
            if passing == Passing::Options && !self.is_mark(end) {
                return self.fail_here("`**options` must be the last parameter");
            }
        }
        Ok(out)
    }

    /// Whether the star collects items or begins the keyword-only parameters.
    fn after_star(&mut self, end: &'static str) -> Parsed<Passing> {
        if !self.eat_mark(",") {
            return Ok(Passing::Args);
        }
        if self.is_mark(end) || self.is_mark("**") || self.is_mark("*") {
            return self.fail_here("a bare `*` needs a parameter after it; remove `*,`");
        }
        Ok(Passing::Keyword)
    }

    /// Reads the lines of a function behind its `head`.
    pub fn function_body(&mut self, head: Function) -> Parsed<Function> {
        if let Some(body) = self.inline_body()? {
            return Ok(Function { body, ..head });
        }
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
        self.untyped_param(mode, name)
    }

    /// An inner parameter whose type comes from its default or use.
    pub fn inferred_param(&mut self) -> Parsed<Param> {
        let mode = if self.eat_word("mutable") { Mode::Mutable } else { Mode::Read };
        let name = self.name("the parameter")?;
        self.untyped_param(mode, name)
    }

    /// A parameter without a type may still supply a default.
    fn untyped_param(&mut self, mode: Mode, name: crate::syntax::tree::Name) -> Parsed<Param> {
        let ty = TypeName {
            form: TypeForm::LeftOut,
            name: name.clone(),
            args: Vec::new(),
            or_none: false,
            is_view: false,
            is_own: false,
        };
        let default = self.eat_mark("=").then(|| self.value()).transpose()?;
        Ok(Param { mode, passing: Passing::Either, name, ty, default })
    }

    /// Reads a single method marker.
    pub fn method_marks(&mut self) -> Parsed<MethodKind> {
        let mut kind = MethodKind::Instance;
        while self.eat_mark("@") {
            let mark = self.name("the mark")?;
            let found = match mark.text.as_str() {
                "property" => MethodKind::Property,
                "staticmethod" => MethodKind::Static,
                "classmethod" => MethodKind::Class,
                other => {
                    let message = format!("there is no `@{other}` for a method");
                    return self.fail(Diagnostic::new(Wrong::Syntax, mark.span, message));
                }
            };

            if kind != MethodKind::Instance {
                let message = if [kind, found].contains(&MethodKind::Property) {
                    "a property takes no other marker; use a regular method instead"
                } else {
                    "a method can have only one of `@staticmethod` or `@classmethod`"
                };
                return self.fail(Diagnostic::new(Wrong::Syntax, mark.span, message));
            }
            if !matches!(self.here().kind, Kind::Newline | Kind::End) {
                let message = format!("`@{}` takes nothing behind it", mark.text);
                return self.fail(Diagnostic::new(Wrong::Syntax, self.here().span, message));
            }

            self.end_line()?;
            kind = found;
        }
        Ok(kind)
    }

    /// Reads `self`, `mutable self`, or untyped `cls` and the comma behind it, if one stands here.
    fn receiver(&mut self) -> Option<Receiver> {
        let start = self.at;
        let mode = self.mode();

        let is_cls = if self.eat_word("self") {
            false
        } else if self.eat_word("cls") && !self.is_mark(":") {
            true
        } else {
            self.at = start;
            return None;
        };

        let span = self.tokens[start].span.to(self.behind());
        self.eat_mark(",");
        Some(Receiver { is_cls, mode, span })
    }

    /// Reads `mutable`, if it stands here.
    fn mode(&mut self) -> Mode {
        if self.eat_word("mutable") {
            Mode::Mutable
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
        let ty = self.parameter_type()?;

        let default = match self.eat_mark("=") {
            true => Some(self.value()?),
            false => None,
        };
        Ok(Param { mode, passing: Passing::Either, name, ty, default })
    }
}
