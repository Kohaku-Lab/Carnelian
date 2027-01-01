//! `match`, and what stands behind each `case`.

use crate::diagnostics::{Diagnostic, Kind as Wrong};
use crate::source::Span;
use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::token::{is_keyword, Kind};
use crate::syntax::tree::{Arm, Case, CaseKind, CasePart, Expr, ExprKind, Name, Stmt, StmtKind};

// The cases of a `match`.
impl Parser {
    /// Only `match subject:` at the end of a logical line starts a matching block.
    pub fn starts_match(&self) -> bool {
        if !self.is_word("match") {
            return false;
        }
        let mut line = self.tokens[self.at + 1..]
            .iter()
            .take_while(|t| !matches!(t.kind, Kind::Newline | Kind::End));
        let Some(first) = line.next() else { return false };
        !matches!(first.kind, Kind::Mark(":" | "="))
            && line.last().is_some_and(|t| t.kind == Kind::Mark(":"))
    }

    /// Reads the rest of a `match` whose cases have lines below them.
    pub fn cases(&mut self) -> Parsed<StmtKind> {
        let subject = self.values()?;
        self.begin_block("`match`")?;

        let arms = self.lines(|parser| {
            let (case, guard) = parser.case_line()?;
            Ok(Arm { case, guard, body: parser.block("`case`")? })
        });
        Ok(StmtKind::Match { subject, arms, is_value: false })
    }

    /// Reads a `match` whose cases each have a value, which `takes` makes a line of.
    pub fn case_values(&mut self, takes: impl Fn(Expr) -> StmtKind) -> Parsed<StmtKind> {
        self.step();
        let subject = self.values()?;
        self.begin_block("`match`")?;

        let arms = self.lines(|parser| {
            let (case, guard) = parser.case_line()?;
            parser.need(":", "after the case")?;
            if parser.here().kind == Kind::Newline {
                let message = "a value is missing behind the case";
                let wrong = Diagnostic::new(Wrong::Syntax, parser.behind(), message);
                return parser.fail(wrong.or("write it on the same line", "case 1: \"one\""));
            }

            let value = parser.value()?;
            parser.end_line()?;
            let span = value.span;
            Ok(Arm { case, guard, body: vec![Stmt { kind: takes(value), span }] })
        });
        Ok(StmtKind::Match { subject, arms, is_value: true })
    }

    /// Reads `case ... if ...`, up to its `:`.
    fn case_line(&mut self) -> Parsed<(Case, Option<Expr>)> {
        if !self.eat_word("case") {
            return self.fail_here("a `match` is made of `case ...:`");
        }

        let case = self.whole_case()?;
        let guard = match self.eat_word("if") {
            true => Some(self.value()?),
            false => None,
        };
        Ok((case, guard))
    }
}

// What one of them says.
impl Parser {
    /// Reads a case, or several with commas between them.
    fn whole_case(&mut self) -> Parsed<Case> {
        let start = self.here().span;
        let first = self.case_or_rest()?;
        if !self.eat_mark(",") {
            return Ok(first);
        }

        let mut all = vec![first];
        all.extend(self.list(":", Self::case_or_rest)?);
        Ok(self.case_from(start, CaseKind::Tuple(all)))
    }

    /// Reads a case, or `*name`.
    fn case_or_rest(&mut self) -> Parsed<Case> {
        let start = self.here().span;
        if !self.eat_mark("*") {
            return self.case();
        }

        let name = self.name("the rest")?;
        let name = Some(name).filter(|name| name.text != "_");
        Ok(self.case_from(start, CaseKind::Rest(name)))
    }

    /// Reads `a | b as name`.
    fn case(&mut self) -> Parsed<Case> {
        let start = self.here().span;
        let mut case = self.case_part()?;

        if self.is_mark("|") {
            let mut all = vec![case];
            while self.eat_mark("|") {
                all.push(self.case_part()?);
            }
            case = self.case_from(start, CaseKind::Either(all));
        }

        if self.eat_word("as") {
            let name = self.name("what is found")?;
            case = self.case_from(start, CaseKind::As(Box::new(case), name));
        }
        Ok(case)
    }

    /// Reads one case without `|`.
    fn case_part(&mut self) -> Parsed<Case> {
        let start = self.here().span;

        let kind = match &self.here().kind {
            Kind::Mark("[") => {
                self.step();
                let all = self.list("]", Self::case_or_rest)?;
                self.need("]", "after the cases for the items")?;
                CaseKind::List(all)
            }
            Kind::Mark("(") => return self.case_in_brackets(),

            Kind::Mark("{") => {
                let message = "matching a dict pattern in `case` is not supported yet";
                let wrong = Diagnostic::new(Wrong::Syntax, start, message);
                return self
                    .fail(wrong.or("check keys in a guard instead", "case d if \"a\" in d:"));
            }

            Kind::Word(word) if !is_keyword(word) => self.named_case()?,
            _ => CaseKind::Value(self.written_value()?),
        };
        Ok(self.case_from(start, kind))
    }

    /// Reads `(a, b)`, or one case in brackets.
    fn case_in_brackets(&mut self) -> Parsed<Case> {
        let start = self.step();
        let mut all = self.list(")", Self::case_or_rest)?;
        let is_open = self.tokens[self.at - 1].kind == Kind::Mark(",");
        self.need(")", "after the cases in brackets")?;

        match (all.len(), is_open) {
            (1, false) => Ok(Case { span: start.to(self.behind()), ..all.remove(0) }),
            _ => Ok(self.case_from(start, CaseKind::Tuple(all))),
        }
    }

    /// Reads a name, or `Shape.Circle(r)`.
    fn named_case(&mut self) -> Parsed<CaseKind> {
        let mut path = vec![self.name("what is found")?];
        while self.eat_mark(".") {
            path.push(self.name("the case")?);
        }

        let parts = match self.eat_mark("(") {
            true => {
                let parts = self.list(")", Self::case_of_part)?;
                self.need(")", "after the cases for the parts")?;
                Some(parts)
            }
            false => None,
        };

        Ok(match (&path[..], &parts) {
            ([name], None) if name.text == "_" => CaseKind::Any,
            ([_], None) => CaseKind::Name(path.remove(0)),
            _ => CaseKind::Made { path, parts },
        })
    }

    /// Reads a case for a part, which may begin with `name=`.
    fn case_of_part(&mut self) -> Parsed<CasePart> {
        let is_named = self.tokens.get(self.at + 1).is_some_and(|one| one.kind == Kind::Mark("="));
        let name: Option<Name> = match is_named {
            true => {
                let name = self.name("a part")?;
                self.step();
                Some(name)
            }
            false => None,
        };
        Ok(CasePart { name, case: self.case()? })
    }

    /// Reads a number, a text, `True`, `False` or `None`.
    fn written_value(&mut self) -> Parsed<Expr> {
        let start = self.here().span;
        let is_negative = self.eat_mark("-");
        let is_number = matches!(self.here().kind, Kind::Int(_) | Kind::Float(_));
        let is_written = is_number || !is_negative && self.is_written();
        if !is_written {
            let message = "a case is a value that is written out, or a name for what is found";
            let wrong = Diagnostic::new(Wrong::Syntax, self.here().span, message);
            return self.fail(wrong.or("compare it behind the case", "case x if x == ...:"));
        }

        let value = self.atom()?;
        if matches!(value.kind, ExprKind::Format(_)) {
            let message = "a case is a value that is written out, and not a formatted text";
            return self.fail(Diagnostic::new(Wrong::Syntax, value.span, message));
        }
        if !is_negative {
            return Ok(value);
        }

        let span = start.to(self.behind());
        Ok(Expr {
            kind: ExprKind::Unary(crate::syntax::tree::Unary::Negative, Box::new(value)),
            span,
        })
    }

    /// Whether a text, `True`, `False` or `None` comes next.
    fn is_written(&self) -> bool {
        let is_word = ["True", "False", "None"].iter().any(|word| self.is_word(word));
        is_word || matches!(self.here().kind, Kind::Text(_) | Kind::Bytes(_))
    }

    /// A case that began at `start` and ends here.
    fn case_from(&self, start: Span, kind: CaseKind) -> Case {
        Case { kind, span: start.to(self.behind()) }
    }
}
