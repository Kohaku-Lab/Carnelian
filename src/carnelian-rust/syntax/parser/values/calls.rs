//! What stands right behind a value.

use crate::diagnostics::{Diagnostic, Kind as Wrong};
use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::token::{is_keyword, Kind};
use crate::syntax::tree::{Arg, Expr, ExprKind};

impl Parser {
    /// Reads a value and the calls, attributes and square brackets behind it.
    pub fn called(&mut self) -> Parsed<Expr> {
        let mut value = self.atom()?;

        loop {
            let start = value.span;
            let of = Box::new(value.clone());

            let kind = if self.eat_mark("(") {
                ExprKind::Call { callee: of, args: self.args()? }
            } else if self.eat_mark(".") {
                ExprKind::Attribute { of, name: self.attribute()? }
            } else if self.eat_mark("[") {
                self.subscript(of)?
            } else {
                return Ok(value);
            };

            value = Expr { kind, span: start.to(self.behind()) };
        }
    }

    /// Reads the arguments of a call and the closing bracket.
    fn args(&mut self) -> Parsed<Vec<Arg>> {
        let mut args = self.list(")", Self::arg)?;

        // A sole generator argument needs no second pair of parentheses.
        if args.len() == 1 && args[0].name.is_none() && self.is_word("for") {
            let element = args.remove(0).value;
            let start = element.span;
            let kind = ExprKind::Generator(Box::new(self.comprehension(element)?));
            let value = Expr { kind, span: start.to(self.behind()) };
            args.push(Arg { name: None, value });
        }
        self.need(")", "after the arguments")?;

        // After the first name, every argument needs one.
        let mut keyword = false;
        let mut options = false;
        for late in &args {
            if let ExprKind::Unpacked { dict, .. } = late.value.kind {
                if !dict && options {
                    let message = "`*items` must come before `**options`";
                    return self.fail(Diagnostic::new(Wrong::Syntax, late.value.span, message));
                }
                options |= dict;
                continue;
            }

            keyword |= late.name.is_some();
            if late.name.is_some() || !keyword && !options {
                continue;
            }
            let message = "this comes after an argument with a name, and has none";
            return self.fail(Diagnostic::new(Wrong::Syntax, late.value.span, message));
        }

        Ok(args)
    }

    /// An optional positional expansion in a tuple or set.
    pub fn spread_item(&mut self) -> Parsed<Expr> {
        if self.is_mark("*") {
            self.unpacked(false)
        } else {
            self.value()
        }
    }

    /// A positional or keyword expansion, including the stars in its source location.
    fn unpacked(&mut self, dict: bool) -> Parsed<Expr> {
        let start = self.step();
        let value = Box::new(self.value()?);
        let span = start.to(value.span);
        Ok(Expr { kind: ExprKind::Unpacked { dict, value }, span })
    }

    /// Reads one positional, named or expanded argument.
    fn arg(&mut self) -> Parsed<Arg> {
        let dict = self.is_mark("**");
        if dict || self.is_mark("*") {
            return Ok(Arg { name: None, value: self.unpacked(dict)? });
        }

        if let Kind::Word(name) = &self.here().kind {
            if !is_keyword(name) && self.tokens[self.at + 1].kind == Kind::Mark(":=") {
                let message = "`:=` must be the first value tested by `if`, `elif` or `while`";
                let wrong = Diagnostic::new(Wrong::Syntax, self.here().span, message);
                return self.fail(wrong.or("give it a line of its own", format!("{name} = ...")));
            }
        }

        let is_named = matches!(&self.here().kind, Kind::Word(word) if !is_keyword(word))
            && self.tokens[self.at + 1].kind == Kind::Mark("=");
        if !is_named {
            return Ok(Arg { name: None, value: self.value()? });
        }

        let name = self.name("the argument")?;
        self.step();
        Ok(Arg { name: Some(name), value: self.value()? })
    }
}
