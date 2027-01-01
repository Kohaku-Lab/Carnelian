//! What to write where a call may fail and nothing says what happens then.

use crate::check::checker::Checker;
use crate::diagnostics::{Diagnostic, Edit, Kind};
use crate::program::Expr;
use crate::source::Span;
use crate::syntax::tree::{self, Name};
use crate::syntax::{lex, write_value, Kind as Token, Token as Piece};
use crate::types::builtins::ERRORS;
use crate::types::{said, Type};

/// What is written at each place.
type Changes = Vec<(Span, String)>;

impl Checker {
    /// Says that nothing is said about a call that may fail.
    pub(super) fn not_handled(&mut self, call: &Expr, raises: &[String], written: &str) {
        let message =
            format!("this may raise {}, and nothing says what happens then", list(raises));

        let (tokens, _) = lex(&self.own_source.text);
        let before = &tokens[..tokens.partition_point(|one| one.span.end <= call.span.start)];
        let after = &tokens[tokens.partition_point(|one| one.span.start < call.span.end)..];
        let alone = stands_alone(before, after.first().map(|one| &one.kind));
        let write = |how: &str| suggestion(before, after, written, how);

        // The first line has to say what goes on.
        let is_said = |error: &&String| self.raises.iter().any(|one| self.covers(one, error));
        let missing: Vec<String> = raises.iter().filter(|error| !is_said(error)).cloned().collect();
        let goes_on = self.also_raises(&missing).map(|mut changes| {
            changes.extend(with_or(call.span, "raise", alone));
            Edit { changes, keeps: true }
        });
        let stops = Edit { changes: with_or(call.span, "stop", alone), keeps: false };

        let wrong = Diagnostic::new(Kind::Error, call.span, message)
            .or("pass it on to the caller", write("raise"))
            .edit(goes_on)
            .or("raise an error of your own", write("raise SomeError(...)"))
            .or("end the program there", write("stop"))
            .edit(stops);
        self.found.push(wrong);
    }

    /// A handler needs an error, not just a value that may be absent.
    pub(super) fn no_failure(
        &mut self,
        value: &tree::Expr,
        ty: &Type,
        how: &tree::Rescue,
        span: Span,
    ) {
        let left = write_value(value);
        if *ty == Type::None {
            let why = "this is always `None`, not an error";
            let wrong = Diagnostic::new(Kind::Type, span, why);

            let (hint, mut action) = match how {
                tree::Rescue::Fallback(_) => unreachable!("fallback takes its own error path"),
                tree::Rescue::Other(error) => {
                    ("raise directly", format!("raise {}", write_value(error)))
                }
                tree::Rescue::Stop => {
                    ("stop directly", "assert False, \"missing value\"".to_owned())
                }
                tree::Rescue::Pass => {
                    ("raise an error of your own", "raise Missing(\"missing value\")".to_owned())
                }
            };

            if !matches!(value.kind, tree::ExprKind::None) {
                action = format!("{left}\n{action}");
            }
            return self.found.push(wrong.or(hint, action));
        }

        if matches!(ty, Type::Maybe(_)) {
            let message = "this cannot fail, but the value may be None";
            let guard = missing_value(value, &left, how);
            self.wrong_type(span, message.to_owned(), "test for None", guard);
            return;
        }

        let why = format!("this is {ty}, cannot fail and cannot be None");
        let wrong = Diagnostic::new(Kind::Type, span, why);
        let repair = match how {
            tree::Rescue::Other(error) => {
                let negated =
                    tree::Expr { kind: tree::ExprKind::Not(Box::new(value.clone())), span };
                let write =
                    format!("if {}:\n    raise {}", write_value(&negated), write_value(error));
                wrong.or("test the value before using it", write)
            }
            tree::Rescue::Stop => wrong.or("test the value explicitly", format!("assert {left}")),
            tree::Rescue::Pass => wrong.or("remove `or raise`", left),
            tree::Rescue::Fallback(_) => unreachable!("fallback takes its own error path"),
        };
        self.found.push(repair);
    }

    /// The changes after which the function at hand may raise these errors, too. `None` where its first line cannot say
    /// that, or has no name for one of them.
    pub(super) fn also_raises(&self, errors: &[String]) -> Option<Changes> {
        if errors.is_empty() {
            return Some(Vec::new());
        }

        let line = self.first_line.as_ref()?;
        let has_name = |error: &String| {
            let name = said(error);
            ERRORS.contains(&name) || self.full(name) == *error && self.errors.contains(error)
        };
        if !errors.iter().all(has_name) {
            return None;
        }

        // One that is a kind of a new one goes, as that stands for it.
        let is_covered =
            |one: &Name| errors.iter().any(|new| self.covers(new, &self.full(&one.text)));
        let stay = line.raises.iter().filter(|one| !is_covered(one));
        let all: Vec<&str> =
            stay.map(|one| &*one.text).chain(errors.iter().map(|one| said(one))).collect();

        let Some(first) = line.raises.first() else {
            return Some(vec![(line.end, format!(" raise {}", all.join(", ")))]);
        };
        Some(vec![(Span::new(first.span.start, line.end.end), all.join(", "))])
    }
}

/// Keep a call's result before testing it, so the call runs only once.
fn missing_value(value: &tree::Expr, left: &str, how: &tree::Rescue) -> String {
    let (binding, name) = match &value.kind {
        tree::ExprKind::Name(_) => (String::new(), left),
        _ => (format!("found = {left}\n"), "found"),
    };

    match how {
        tree::Rescue::Other(error) => {
            format!("{binding}if {name} is None:\n    raise {}", write_value(error))
        }
        tree::Rescue::Stop => format!("{binding}assert {name} is not None"),
        tree::Rescue::Fallback(_) => unreachable!("fallback takes its own error path"),
        tree::Rescue::Pass => {
            format!("{binding}if {name} is None:\n    raise Missing(\"missing value\")")
        }
    }
}

/// Show a complete `with` line for one named resource, and just the expression for one of several.
fn suggestion(before: &[Piece], after: &[Piece], written: &str, how: &str) -> String {
    let with = matches!(before.last().map(|one| &one.kind), Some(Token::Word(w)) if w == "with");
    let named = matches!(after.first().map(|one| &one.kind), Some(Token::Word(w)) if w == "as");
    let value = format!("{written} or {how}");
    if with && named && after.get(2).is_some_and(|one| one.kind == Token::Mark(":")) {
        if let Token::Word(name) = &after[1].kind {
            return format!("with ({value}) as {name}:");
        }
    }
    if with || named {
        return format!("({value})");
    }
    value
}

/// `or raise` behind a call, with brackets around both where other words stand beside them.
fn with_or(span: Span, how: &str, alone: bool) -> Changes {
    let behind = Span::new(span.end, span.end);
    if alone {
        return vec![(behind, format!(" or {how}"))];
    }
    let before = Span::new(span.start, span.start);
    vec![(before, "(".to_owned()), (behind, format!(" or {how})"))]
}

/// Whether nothing beside a value would be taken together with the `or` behind it.
fn stands_alone(before: &[Piece], after: Option<&Token>) -> bool {
    let is_end = match after {
        Some(Token::Mark(mark)) => [")", ",", "]", "}", ":", ";"].contains(mark),
        Some(Token::FormatClose { .. }) | None => true,
        Some(one) => is_line(one),
    };
    is_end && (begins_value(before) || walks(before) && after == Some(&Token::Mark(":")))
}

/// Whether a value that comes behind these begins there.
fn begins_value(before: &[Piece]) -> bool {
    match before.last().map(|one| &one.kind) {
        Some(Token::Mark(mark)) => {
            let opens = ["(", ",", "[", "{", ":", ";"].contains(mark);
            opens || mark.ends_with('=') && !["==", "!=", "<=", ">="].contains(mark)
        }
        Some(Token::Word(word)) => word == "return",
        Some(Token::FormatOpen) | None => true,
        Some(one) => is_line(one),
    }
}

/// Whether the source of a `for` line comes behind these, and not that of a comprehension.
fn walks(before: &[Piece]) -> bool {
    let is_word = |one: &Piece, word: &str| matches!(&one.kind, Token::Word(own) if own == word);
    let line = before.rsplit(|one| is_line(&one.kind)).next().unwrap_or_default();
    let is_in = line.last().is_some_and(|one| is_word(one, "in"));
    is_in && is_word(&line[0], "for")
}

/// Whether a piece stands between two lines.
fn is_line(one: &Token) -> bool {
    matches!(one, Token::Newline | Token::Indent | Token::Dedent | Token::End)
}

/// The first line of a function that somebody can write more errors into.
#[derive(Clone, Debug)]
pub struct FirstLine {
    /// The errors that stand there.
    raises: Vec<Name>,
    /// The place behind the last of it, before the `:`.
    end: Span,
}

impl FirstLine {
    /// That of this function, unless what it may raise is said somewhere else.
    pub fn of(function: &tree::Function, is_test: bool) -> Option<Self> {
        let is_free = function.contract.is_none() && !function.is_copy && !function.is_added;
        let is_special = function.name.text.starts_with("__") && function.name.text != "__init__";
        (is_free && !is_special && !is_test)
            .then(|| Self { raises: function.raises.clone(), end: function.end })
    }
}

/// Names in words.
fn list(names: &[String]) -> String {
    let names: Vec<String> = names.iter().map(|name| format!("`{}`", said(name))).collect();
    names.join(" or ")
}
