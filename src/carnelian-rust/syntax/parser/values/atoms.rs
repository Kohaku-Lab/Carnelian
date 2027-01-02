//! Values without operators.

use crate::diagnostics::{Diagnostic, Kind as Wrong};
use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::token::{is_keyword, Kind, Token};
use crate::syntax::tree::{Expr, ExprKind, FormatPart};

impl Parser {
    /// Reads a number, a text, a name or something in brackets.
    pub fn atom(&mut self) -> Parsed<Expr> {
        let Token { kind, span } = self.here().clone();

        let kind = match kind {
            Kind::Int(digits) => ExprKind::Int(digits),
            Kind::Float(digits) => ExprKind::Float(digits),
            Kind::Text(_) | Kind::FormatBegin => return self.text_atom(),
            Kind::Bytes(_) => return self.bytes_atom(),
            Kind::TemplateBegin => {
                let kind = ExprKind::Template(self.format_parts()?);
                return Ok(Expr { kind, span: span.to(self.behind()) });
            }

            Kind::Word(text) if text == "True" => ExprKind::Bool(true),
            Kind::Word(text) if text == "False" => ExprKind::Bool(false),
            Kind::Word(text) if text == "None" => ExprKind::None,
            Kind::Word(text) if !is_keyword(&text) => ExprKind::Name(text),

            Kind::Mark("(") => return self.bracketed(),
            Kind::Mark("[") => return self.list_value(),
            Kind::Mark("{") => return self.dict_value(),
            other => return self.no_atom(&other),
        };

        self.step();
        Ok(Expr { kind, span })
    }

    /// Says what stands where a value should begin.
    fn no_atom<T>(&mut self, found: &Kind) -> Parsed<T> {
        if let Some(way) = self.way_to_leave() {
            return self.no_way(way, "if ...:".to_owned());
        }

        if matches!(found, Kind::Word(text) if text == "yield") {
            let message = "`yield` does not receive a value from the caller";
            let wrong = Diagnostic::new(Wrong::Syntax, self.here().span, message);
            return self.fail(wrong.or("put it on a line of its own", "yield value"));
        }
        self.fail_here(format!("a value is missing; here is {}", found.say()))
    }

    /// Reads one or more adjacent texts and formatted texts, joining them into one.
    fn text_atom(&mut self) -> Parsed<Expr> {
        let start = self.here().span;
        let mut plain = String::new();
        let mut parts: Option<Vec<FormatPart>> = None;

        loop {
            match self.here().kind.clone() {
                Kind::Text(more) => {
                    self.step();
                    match &mut parts {
                        Some(list) => push_text(list, more),
                        None => plain.push_str(&more),
                    }
                }

                Kind::FormatBegin => {
                    let more = self.format_parts()?;
                    let list = parts.get_or_insert_with(|| {
                        let first = std::mem::take(&mut plain);
                        if first.is_empty() {
                            Vec::new()
                        } else {
                            vec![FormatPart::Text(first)]
                        }
                    });

                    for part in more {
                        match part {
                            FormatPart::Text(text) => push_text(list, text),
                            other => list.push(other),
                        }
                    }
                }

                Kind::Bytes(_) => {
                    return self.fail_here(
                        "str and bytes cannot be joined; put `b` before both, or neither",
                    );
                }
                _ => break,
            }
        }

        let kind = match parts {
            Some(parts) => ExprKind::Format(parts),
            None => ExprKind::Text(plain),
        };
        Ok(Expr { kind, span: start.to(self.behind()) })
    }

    /// Reads one or more adjacent bytes literals, joining them into one.
    fn bytes_atom(&mut self) -> Parsed<Expr> {
        let start = self.here().span;
        let mut all = Vec::new();

        while let Kind::Bytes(more) = self.here().kind.clone() {
            self.step();
            all.extend(more);
        }
        if matches!(self.here().kind, Kind::Text(_) | Kind::FormatBegin) {
            return self
                .fail_here("bytes and str cannot be joined; put `b` before both, or neither");
        }
        Ok(Expr { kind: ExprKind::Bytes(all), span: start.to(self.behind()) })
    }

    /// Reads what an `if` asks. A name that gets the whole of it needs no brackets.
    pub fn condition(&mut self) -> Parsed<Expr> {
        let start = self.here().span;
        match self.binding()? {
            Some(kind) => Ok(Expr { kind, span: start.to(self.behind()) }),
            None => self.value(),
        }
    }

    /// Reads `name := value`, if that stands here.
    fn binding(&mut self) -> Parsed<Option<ExprKind>> {
        if self.tokens.get(self.at + 1).is_none_or(|token| token.kind != Kind::Mark(":=")) {
            return Ok(None);
        }

        let name = self.name("the value of this condition")?;
        self.step();
        let value = Box::new(self.value()?);
        Ok(Some(ExprKind::Bind { name, value }))
    }

    /// Reads a value in brackets, or a tuple; its place includes them.
    fn bracketed(&mut self) -> Parsed<Expr> {
        let start = self.step();
        if let Some(kind) = self.binding()? {
            self.need(")", "after the value that gets the name")?;
            return Ok(Expr { kind, span: start.to(self.behind()) });
        }

        let mut all = self.list(")", Self::spread_item)?;
        let is_open = self.tokens[self.at - 1].kind == Kind::Mark(",");
        if !is_open && matches!(all.as_slice(), [Expr { kind: ExprKind::Unpacked { .. }, .. }]) {
            return self.fail_here("a starred tuple item needs a comma; write `(*items,)`");
        }
        if all.len() == 1 && !is_open && self.is_word("for") {
            let kind = ExprKind::Generator(Box::new(self.comprehension(all.remove(0))?));
            self.need(")", "after the generator expression")?;
            return Ok(Expr { kind, span: start.to(self.behind()) });
        }
        self.need(")", "after the value in brackets")?;

        let span = start.to(self.behind());
        Ok(match (all.len(), is_open) {
            (1, false) => Expr { span, ..all.remove(0) },
            _ => Expr { kind: ExprKind::Tuple(all), span },
        })
    }

    /// Reads a value, or several with commas between them, which are a tuple.
    pub fn values(&mut self) -> Parsed<Expr> {
        let first = self.spread_item()?;
        if !self.is_mark(",") && matches!(first.kind, ExprKind::Unpacked { .. }) {
            return self.fail_here("a starred tuple item needs a comma; write `(*items,)`");
        }
        if !self.is_mark(",") {
            return Ok(first);
        }

        let start = first.span;
        let mut all = vec![first];
        while self.eat_mark(",") {
            let is_over = matches!(self.here().kind, Kind::Newline | Kind::Mark("=" | ":" | "]"));
            if is_over {
                break;
            }
            all.push(self.spread_item()?);
        }
        Ok(Expr { kind: ExprKind::Tuple(all), span: start.to(self.behind()) })
    }
}

/// Appends literal text to format parts, merging with a trailing text part.
fn push_text(parts: &mut Vec<FormatPart>, text: String) {
    if text.is_empty() {
        return;
    }
    match parts.last_mut() {
        Some(FormatPart::Text(prev)) => prev.push_str(&text),
        _ => parts.push(FormatPart::Text(text)),
    }
}
