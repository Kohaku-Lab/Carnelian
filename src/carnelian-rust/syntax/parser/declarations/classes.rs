//! Classes with their fields and methods.

use crate::diagnostics::{Diagnostic, Kind as Wrong};
use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::token::Kind;
use crate::syntax::tree::{
    Class, Const, Function, Implement, MethodKind, Name, Param, Trait, TypeName,
};

/// What a line of a class is.
enum Member {
    Field(Param),
    Const(Const),
    Method(Function),
    Nothing,
}

impl Parser {
    /// Reads a class behind its `class`, or a struct behind its `struct`. `derives` stand above it.
    pub fn class(&mut self, derives: Vec<Name>, is_struct: bool) -> Parsed<Class> {
        let what = if is_struct { "the struct" } else { "the class" };
        let name = self.name(what)?;
        let generics = self.generics()?;
        let bases = self.class_bases(&name.text)?;

        self.begin_block(what)?;
        let doc = self.doc()?;
        let (fields, methods, maker) = (Vec::new(), Vec::new(), None);

        let mut class = Class {
            exported: None,
            releases: None,
            derives,
            name,
            generics,
            bases,
            added: Vec::new(),

            is_struct,
            doc,
            consts: Vec::new(),
            fields,
            methods,
            maker,
        };

        for line in self.lines(Self::member) {
            match line {
                Member::Field(field) => class.fields.push(field),
                Member::Const(one) => class.consts.push(one),
                Member::Method(method) => class.methods.push(method),
                Member::Nothing => {}
            }
        }
        Ok(class)
    }

    /// Reads `(Base, ...)` behind a class name, rejecting keyword class options like `metaclass=`.
    fn class_bases(&mut self, class_name: &str) -> Parsed<Vec<TypeName>> {
        if !self.eat_mark("(") {
            return Ok(Vec::new());
        }

        let bases = self.list(")", |parser| {
            let base = parser.type_name()?;
            if parser.is_mark("=") {
                let message = "class options like `metaclass=...` are not used";
                let wrong = Diagnostic::new(Wrong::Syntax, base.name.span, message);
                return parser
                    .fail(wrong.or("leave out the option", format!("class {class_name}:")));
            }
            Ok(base)
        })?;
        self.need(")", "after what it is a kind of")?;
        Ok(bases)
    }

    /// Reads a trait behind its `trait`.
    pub fn contract(&mut self) -> Parsed<Trait> {
        let name = self.name("the trait")?;
        self.begin_block("the trait")?;
        let doc = self.doc()?;

        // A method with a `:` has its lines here, and one without has to come with the type.
        let (mut needed, mut methods) = (Vec::new(), Vec::new());
        let lines = self.lines(|parser| {
            if parser.eat_mark("@") {
                let mark = parser.name("the mark")?;
                let message =
                    format!("a trait only declares instance methods, not `@{}`", mark.text);
                return parser.fail(Diagnostic::new(Wrong::Syntax, mark.span, message));
            }
            if !parser.starts_def() {
                return parser.fail_here("a trait is made of `def name(self, ...)`");
            }

            let head = parser.function_head(|parser| parser.param("the parameter"))?;
            if parser.is_mark(":") {
                return Ok((parser.function_body(head)?, true));
            }
            parser.end_line()?;
            Ok((head, false))
        });

        for (method, has_lines) in lines {
            if has_lines { &mut methods } else { &mut needed }.push(method);
        }
        Ok(Trait { name, doc, needed, methods })
    }

    /// Reads `contract for target:` or `target:` behind `implement`, with the methods.
    pub fn implement(&mut self) -> Parsed<Implement> {
        let first = self.type_name()?;
        let (contract, target) = match self.eat_word("for") {
            true => (Some(first), self.type_name()?),
            false => (None, first),
        };

        self.begin_block("`implement`")?;
        let has_contract = contract.is_some();
        let lines = self.lines(|parser| match parser.member()? {
            Member::Field(field) => {
                let message = "`implement` adds methods, and a field stands with its class";
                parser.fail(Diagnostic::new(Wrong::Syntax, field.name.span, message))
            }
            Member::Const(one) => {
                let message = "`implement` adds methods, and a constant stands with its class";
                parser.fail(Diagnostic::new(Wrong::Syntax, one.name.span, message))
            }

            Member::Method(method)
                if has_contract && method.method_kind != MethodKind::Instance =>
            {
                let mark = match method.method_kind {
                    MethodKind::Static => "@staticmethod",
                    _ => "@classmethod",
                };

                let message = format!("a trait implementation cannot have `{mark}`");
                parser.fail(Diagnostic::new(Wrong::Syntax, method.name.span, message))
            }
            line => Ok(line),
        });

        let methods = lines.into_iter().filter_map(|line| match line {
            Member::Method(method) => Some(method),
            _ => None,
        });
        Ok(Implement { contract, target, methods: methods.collect() })
    }

    /// Reads a field, a class constant, a method or `pass`.
    fn member(&mut self) -> Parsed<Member> {
        let method_kind = self.method_marks()?;
        if method_kind != MethodKind::Instance {
            if !self.starts_def() {
                let mark = if method_kind == MethodKind::Static {
                    "@staticmethod"
                } else {
                    "@classmethod"
                };
                return self.fail_here(format!("`{mark}` stands above `def`"));
            }
            return Ok(Member::Method(Function { method_kind, ..self.function()? }));
        }

        if self.starts_def() {
            return Ok(Member::Method(self.function()?));
        }

        let is_const = matches!(self.here().kind, Kind::Word(_))
            && self.tokens.get(self.at + 1).is_some_and(|one| one.kind == Kind::Mark("="));
        if is_const {
            let name = self.name("the constant")?;
            self.step();
            let value = self.values()?;
            self.end_line()?;
            return Ok(Member::Const(Const { name, others: Vec::new(), ty: None, value }));
        }

        let member = match self.eat_word("pass") {
            true => Member::Nothing,
            false => Member::Field(self.param("the field")?),
        };

        self.end_line()?;
        Ok(member)
    }
}
