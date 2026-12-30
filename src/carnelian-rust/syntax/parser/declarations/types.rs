//! Types.

use crate::diagnostics::{Diagnostic, Kind as Wrong};
use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::token::Kind;
use crate::syntax::tree::{Generic, Name, TypeForm, TypeName};

impl Parser {
    /// Reads a type, with the types in its brackets.
    pub fn type_name(&mut self) -> Parsed<TypeName> {
        let mut first = self.single_type()?;
        if !self.eat_mark("|") {
            return Ok(first);
        }

        if !self.is_word("None") {
            let is_view = std::mem::take(&mut first.is_view);
            let is_own = std::mem::take(&mut first.is_own);
            let name = Name { text: String::new(), span: first.name.span };
            let mut args = vec![first];

            loop {
                args.push(self.single_type()?);
                if !self.eat_mark("|") || self.is_word("None") {
                    break;
                }
            }
            first = TypeName { form: TypeForm::Union, name, args, or_none: false, is_view, is_own };
        }

        first.or_none = self.eat_word("None");
        if self.is_mark("|") {
            let wrong = Diagnostic::new(Wrong::Syntax, self.here().span, "`None` goes last");
            return self.fail(wrong.or("how it is written", "int | str | None"));
        }
        Ok(first)
    }

    /// One type on either side of `|`.
    fn single_type(&mut self) -> Parsed<TypeName> {
        if self.is_word("None") {
            let message = "`None` stands behind another type; what gives nothing says nothing";
            let wrong = Diagnostic::new(Wrong::Syntax, self.here().span, message);
            return self.fail(wrong.or("how it is written", "int | None"));
        }
        if self.is_mark("(") {
            return self.function_type();
        }

        // `any`, `view` and `own` may be names, so only a name behind one makes it this word.
        let is_before_name = |parser: &Self| matches!(&parser.tokens[parser.at + 1].kind, Kind::Word(word) if word != "and");
        let is_view = self.is_word("view") && is_before_name(self);
        let is_own = self.is_word("own") && is_before_name(self);
        if is_view || is_own {
            self.step();
        }

        let is_any = is_before_name(self);
        let form = match self.is_word("any") && is_any {
            true => TypeForm::Any,
            false => TypeForm::Named,
        };

        if matches!(form, TypeForm::Any) {
            self.step();
        }
        let name = self.name("the type")?;

        let mut args = Vec::new();
        if self.eat_mark("[") {
            args = self.list("]", Self::type_name)?;
            self.need("]", "after the type in brackets")?;
        }

        Ok(TypeName { form, name, args, or_none: false, is_view, is_own })
    }

    /// Reads `(int, str) -> bool`. Without `->` such a function gives nothing.
    fn function_type(&mut self) -> Parsed<TypeName> {
        let start = self.step();
        let args = self.list(")", Self::type_name)?;
        self.need(")", "after what the function takes")?;

        let gives = match self.eat_mark("->") {
            true => Some(Box::new(self.type_name()?)),
            false => None,
        };
        let name = Name { text: "def".to_owned(), span: start.to(self.behind()) };
        let form = TypeForm::Function(gives);
        Ok(TypeName { form, name, args, or_none: false, is_view: false, is_own: false })
    }

    /// Reads `[T, U: Ordered and Key]`, if it stands here.
    pub fn generics(&mut self) -> Parsed<Vec<Generic>> {
        if !self.eat_mark("[") {
            return Ok(Vec::new());
        }

        let all = self.list("]", |parser| {
            let name = parser.name("the type")?;
            let mut bounds = Vec::new();
            if parser.eat_mark(":") {
                bounds.push(parser.type_name()?);
                while parser.eat_word("and") {
                    bounds.push(parser.type_name()?);
                }
            }

            Ok(Generic { name, bounds })
        })?;
        self.need("]", "after the types in brackets")?;
        Ok(all)
    }
}
