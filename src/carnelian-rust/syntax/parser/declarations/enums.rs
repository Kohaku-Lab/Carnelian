//! Enums, and the names that a file gives to values and types.

use crate::diagnostics::{Diagnostic, Kind as Wrong};
use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::token::Kind;
use crate::syntax::tree::{Alias, Const, Enum, Function, Item, MethodKind, Name, Variant};

/// What a line of an enum is.
enum Member {
    Variant(Variant),
    Const(Const),
    Method(Box<Function>),
}

impl Parser {
    /// Reads an enum behind its `enum`. `derives` stand above it.
    pub fn enumeration(&mut self, derives: Vec<Name>) -> Parsed<Enum> {
        let name = self.name("the enum")?;
        self.begin_block("the enum")?;
        let doc = self.doc()?;

        let (consts, variants, methods) = (Vec::new(), Vec::new(), Vec::new());
        let mut made = Enum {
            exported: None,
            derives,
            name,
            doc,
            consts,
            variants,
            methods,
            contracts: Vec::new(),
        };

        for line in self.lines(Self::enum_member) {
            match line {
                Member::Variant(variant) => made.variants.push(variant),
                Member::Const(one) => made.consts.push(one),
                Member::Method(method) => made.methods.push(*method),
            }
        }
        Ok(made)
    }

    /// Reads `Name`, `Name(part: type)`, `NAME = value` or a method.
    fn enum_member(&mut self) -> Parsed<Member> {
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
            return Ok(Member::Method(Box::new(Function { method_kind, ..self.function()? })));
        }

        if self.starts_def() {
            return Ok(Member::Method(Box::new(self.function()?)));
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

        let name = self.name("one of the enum")?;
        let mut parts = Vec::new();
        if self.eat_mark("(") {
            parts = self.list(")", |parser| parser.param("the part"))?;
            self.need(")", "after the parts")?;
        }
        self.end_line()?;
        Ok(Member::Variant(Variant { name, parts }))
    }

    /// Reads `name = value`, `name: type = value` or `type name = type`, if one stands here.
    pub fn named_for_all(&mut self) -> Parsed<Option<Item>> {
        let next = |far: usize| self.tokens.get(self.at + far).map(|one| &one.kind);
        let is_word = |far: usize| matches!(next(far), Some(Kind::Word(_)));

        // A name for a type.
        if self.is_word("type") && is_word(1) && next(2) == Some(&Kind::Mark("[")) {
            let span = self.tokens[self.at + 2].span;
            let message = "generic type aliases are not supported yet";
            let wrong = Diagnostic::new(Wrong::Syntax, span, message);
            return self.fail(wrong.or("use a generic class instead", "class Pair[T]:"));
        }

        if self.is_word("type") && is_word(1) && next(2) == Some(&Kind::Mark("=")) {
            let distinct =
                matches!(next(3), Some(Kind::Word(word)) if word == "distinct") && is_word(4);
            self.step();
            let name = self.name("the type")?;
            self.step();

            if distinct {
                self.step();
            }
            let ty = self.whole_type()?;
            self.end_line()?;
            return Ok(Some(Item::Alias(Alias { name, distinct, ty })));
        }

        // A name for a value.
        if !is_word(0) || !matches!(next(1), Some(Kind::Mark("=" | ":" | ","))) {
            return Ok(None);
        }

        let name = self.name("the value")?;
        let mut others = Vec::new();
        while self.eat_mark(",") {
            others.push(self.name("the next value")?);
        }

        let ty = match others.is_empty() && self.eat_mark(":") {
            true => Some(self.type_name()?),
            false => None,
        };
        self.need("=", "before the value")?;
        let value = self.values()?;
        self.end_line()?;
        Ok(Some(Item::Const(Const { name, others, ty, value })))
    }
}
