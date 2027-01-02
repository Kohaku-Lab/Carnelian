//! Types.

use crate::diagnostics::{Diagnostic, Kind as Wrong};
use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::token::Kind;
use crate::syntax::tree::{Generic, Name, TypeForm, TypeName};
use crate::syntax::write_type;

impl Parser {
    /// The error clause of a function or a function type. A bare clause names the root.
    pub(super) fn error_clause(&mut self, in_head: bool) -> Parsed<Vec<Name>> {
        if !self.eat_raise() {
            return Ok(Vec::new());
        }
        if in_head && !self.is_mark(":") {
            return self.list(":", |parser| parser.name("the error"));
        }

        let name = match self.here().kind {
            Kind::Word(_) => self.name("the error")?,
            _ => Name { text: "Exception".to_owned(), span: self.behind() },
        };
        Ok(vec![name])
    }

    /// Reads a type, with the types in its brackets.
    pub fn type_name(&mut self) -> Parsed<TypeName> {
        self.read_type(true)
    }

    /// Reads a type. Unless it is `nested`, a `raise` behind it is left for the function.
    fn read_type(&mut self, nested: bool) -> Parsed<TypeName> {
        let mut first = self.single_type()?;
        if let TypeForm::Iteration { raises, grouped: false, .. } = &mut first.form {
            if nested {
                *raises = self.error_clause(false)?;
            }
        }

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

        if let Kind::Text(inner) = self.here().kind.clone() {
            let message = "types need no quotes; forward class names work directly";
            let wrong = Diagnostic::new(Wrong::Syntax, self.here().span, message);
            return self.fail(wrong.or("write the type directly", inner));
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

        let form = if name.text == "Iterator" && matches!(form, TypeForm::Named) {
            TypeForm::Iteration { yields: false, raises: Vec::new(), grouped: false }
        } else {
            form
        };
        Ok(TypeName { form, name, args, or_none: false, is_view, is_own })
    }

    /// A callback type with no enclosing comma list, such as a type alias.
    pub fn whole_type(&mut self) -> Parsed<TypeName> {
        let mut ty = self.type_name()?;
        if let TypeForm::Function { raises, grouped: false, .. } = &mut ty.form {
            while !raises.is_empty() && self.eat_mark(",") {
                raises.push(self.name("the error")?);
                ty.name.span = ty.name.span.to(self.behind());
            }
        }
        Ok(ty)
    }

    /// The type behind the `->` of a function.
    pub fn result_type(&mut self) -> Parsed<TypeName> {
        let ty = self.given_type()?;
        if let TypeForm::Function { raises, grouped: false, .. } = &ty.form {
            if !raises.is_empty() {
                let why = "`raise` could belong to this function or the one it returns";
                let wrong = Diagnostic::new(Wrong::Syntax, ty.name.span, why);
                let write = format!("-> ({})", write_type(&ty));
                return self.fail(wrong.or("group the returned function type", write));
            }
        }
        Ok(ty)
    }

    /// Keep an explicit `-> None` only as spelling, not as an extra type.
    pub(super) fn result_arrow(&mut self) -> (bool, bool) {
        if !self.eat_mark("->") {
            return (false, false);
        }
        if self.is_word("None")
            && self.tokens[self.at + 1].kind != Kind::Mark("|")
            && self.eat_word("None")
        {
            return (false, true);
        }
        (true, false)
    }

    /// The result of a function or the item of a producer.
    fn given_type(&mut self) -> Parsed<TypeName> {
        if !self.eat_word("yield") {
            return self.read_type(false);
        }
        let name = Name { text: "Iterator".to_owned(), span: self.behind() };
        let args = vec![self.read_type(false)?];
        let form = TypeForm::Iteration { yields: true, raises: Vec::new(), grouped: false };
        Ok(TypeName { form, name, args, or_none: false, is_view: false, is_own: false })
    }

    /// A parameter type, with a repair for an ungrouped list of errors.
    pub fn parameter_type(&mut self) -> Parsed<TypeName> {
        let ty = self.type_name()?;
        let (TypeForm::Function { raises, grouped: false, .. }
        | TypeForm::Iteration { raises, grouped: false, .. }) = &ty.form
        else {
            return Ok(ty);
        };
        if raises.is_empty() || !self.is_mark(",") {
            return Ok(ty);
        }

        let next = |n: usize| self.tokens.get(self.at + n).map(|token| &token.kind);
        if let (Some(Kind::Word(error)), Some(Kind::Mark("," | ")"))) = (next(1), next(2)) {
            let write = format!("({}, {error})", write_type(&ty));
            let why = "multiple errors in a parameter need parentheses around the function type";
            let wrong = Diagnostic::new(Wrong::Syntax, self.here().span, why);
            return self.fail(wrong.or("group the function type", write));
        }
        Ok(ty)
    }

    /// Without an arrow, parentheses group a single callback or describe a function giving nothing.
    fn function_type(&mut self) -> Parsed<TypeName> {
        let start = self.step();
        let mut mutable = Vec::new();
        let mut args = self.list(")", |parser| {
            mutable.push(parser.eat_word("mutable"));
            parser.type_name()
        })?;
        self.need(")", "after what the function takes")?;

        if !self.is_mark("->") && !args.is_empty() && !mutable.contains(&true) {
            let mut one = args.remove(0);
            let callback = matches!(one.form, TypeForm::Function { .. });
            if let TypeForm::Function { raises, grouped, .. }
            | TypeForm::Iteration { raises, grouped, .. } = &mut one.form
            {
                let single = args.is_empty() && (callback || self.is_word("raise"));
                let errors = !raises.is_empty()
                    && args.iter().all(|arg| arg.args.is_empty() && !arg.or_none);

                if single || errors {
                    raises.extend(args.into_iter().map(|arg| arg.name));
                    *grouped = true;
                    one.name.span = start.to(self.behind());
                    return Ok(one);
                }
            }

            args.insert(0, one);
        }

        let (has_type, says_none) = self.result_arrow();
        let gives = match has_type {
            true => Some(Box::new(self.given_type()?)),
            false => None,
        };
        let raises = self.error_clause(false)?;

        let name = Name { text: "def".to_owned(), span: start.to(self.behind()) };
        let form = TypeForm::Function {
            gives,
            raises,
            grouped: false,
            mutable: mutable.into(),
            says_none,
        };
        Ok(TypeName { form, name, args, or_none: false, is_view: false, is_own: false })
    }

    /// Reads `[T, U: Ordered and Key]`, if it stands here.
    pub fn generics(&mut self) -> Parsed<Vec<Generic>> {
        if !self.eat_mark("[") {
            return Ok(Vec::new());
        }

        let all = self.list("]", Self::generic_param)?;
        self.need("]", "after the types in brackets")?;
        Ok(all)
    }

    /// Reads one type parameter inside `[...]`, reporting unsupported Python forms clearly.
    fn generic_param(&mut self) -> Parsed<Generic> {
        if self.is_mark("**") {
            return self.fail_here("parameter packs like `[**P]` are not supported yet");
        }
        if self.is_mark("*") {
            return self.fail_here("type variable tuples like `[*Ts]` are not supported yet");
        }

        let name = self.name("the type")?;
        let mut bounds = Vec::new();
        if self.eat_mark(":") {
            if self.is_mark("(") {
                let message =
                    "constrained type parameters like `[T: (int, str)]` are not supported yet";
                let wrong = Diagnostic::new(Wrong::Syntax, self.here().span, message);
                return self.fail(wrong.or("use a union or a trait", "int | str"));
            }

            bounds.push(self.type_name()?);
            while self.eat_word("and") {
                bounds.push(self.type_name()?);
            }
        }

        if self.is_mark("=") {
            let message = "default type parameters like `[T = int]` are not supported yet";
            let wrong = Diagnostic::new(Wrong::Syntax, self.here().span, message);
            return self.fail(wrong.or("leave out the default", format!("[{}]", name.text)));
        }

        Ok(Generic { name, bounds })
    }
}
