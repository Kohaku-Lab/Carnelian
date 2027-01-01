//! The places, names and sequences to the left of an assignment.

use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::token::Kind;
use crate::syntax::tree::{Expr, ExprKind, Name, StmtKind, Target};

impl Parser {
    /// Deletion takes places, not a remainder to collect.
    pub(super) fn deletion(&mut self) -> Parsed<StmtKind> {
        let target = self.pattern()?;
        if target.has_rest() {
            return self.fail_here("`del` has no items to collect; leave out `*`");
        }
        Ok(StmtKind::Delete(target.place()))
    }

    /// Reads one or several targets. A comma in brackets may stand at the end.
    pub fn pattern(&mut self) -> Parsed<Target> {
        self.sequence(false)
    }

    /// A square bracket always means a sequence, even around a single target.
    fn sequence(&mut self, square: bool) -> Parsed<Target> {
        let mut parts = Vec::new();
        let mut rest = false;
        let mut several = square;
        loop {
            let star = self.is_mark("*");
            if star && rest {
                return self.fail_here("only one name can take the rest; leave out this `*`");
            }
            if star {
                rest = true;
                self.step();
            }

            let part = self.single_target()?;
            parts.push(if star { Target::Rest(Box::new(part)) } else { part });
            if !self.eat_mark(",") {
                break;
            }
            several = true;
            if self.is_mark(")") || self.is_mark("]") || self.is_mark("=") || self.is_word("in") {
                break;
            }
        }

        if several {
            Ok(Target::Several(parts))
        } else if rest {
            self.fail_here("a starred name needs a comma; write `*rest, = xs`")
        } else {
            Ok(parts.remove(0))
        }
    }

    /// A single destination, including a grouped sequence.
    pub(super) fn single_target(&mut self) -> Parsed<Target> {
        if (self.is_mark("(") || self.is_mark("[")) && !self.projection_follows() {
            let square = self.is_mark("[");
            self.step();
            let inside = self.sequence(square)?;
            self.need(if square { "]" } else { ")" }, "after the targets")?;
            return Ok(inside);
        }

        let value = self.called()?;
        self.target_leaf(value)
    }

    /// A read-modify-write operation takes just one leaf, not a sequence.
    pub(super) fn target_leaf(&mut self, value: Expr) -> Parsed<Target> {
        match value.kind {
            ExprKind::Name(text) => Ok(Target::Name(Name { text, span: value.span })),
            ExprKind::Attribute { .. } | ExprKind::Index { .. } | ExprKind::Slice { .. } => {
                Ok(Target::Place(Box::new(value)))
            }
            _ => self.no_target(value.span),
        }
    }

    /// The next mark outside all brackets on the line, starting at the current token.
    fn outside(&self) -> impl Iterator<Item = (usize, &Kind)> {
        let mut depth = 0;
        self.tokens
            .iter()
            .enumerate()
            .skip(self.at)
            .take_while(|(_, t)| !matches!(t.kind, Kind::Newline | Kind::Mark(";")))
            .filter_map(move |(at, token)| {
                match token.kind {
                    Kind::Mark("(" | "[" | "{") => depth += 1,
                    Kind::Mark(")" | "]" | "}") => depth -= 1,
                    _ => {}
                }

                (depth == 0).then_some((at, &token.kind))
            })
    }

    /// Whether a bracketed expression is the receiver of a call, field or subscript.
    fn projection_follows(&self) -> bool {
        let Some((end, _)) = self.outside().next() else { return false };
        matches!(self.tokens.get(end + 1).map(|t| &t.kind), Some(Kind::Mark("." | "[" | "(")))
    }

    /// A top-level annotation or assignment, not a keyword argument or a lambda default.
    pub(super) fn has_assignment(&self) -> bool {
        self.outside()
            .take_while(|(_, kind)| !matches!(kind, Kind::Word(word) if word == "lambda"))
            .any(|(_, kind)| matches!(kind, Kind::Mark("=" | ":")))
    }

    /// Whether parentheses enclose the complete list of context managers.
    pub(super) fn grouped_contexts(&self) -> bool {
        if !self.is_mark("(") {
            return false;
        }
        let Some((end, _)) = self.outside().next() else { return false };
        matches!(self.tokens.get(end + 1).map(|t| &t.kind), Some(Kind::Mark(":")))
    }
}
