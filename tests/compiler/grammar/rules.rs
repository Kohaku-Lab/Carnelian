//! `docs/language/grammar.md` as forms.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

/// The right side of a rule.
#[derive(Debug)]
pub enum Form {
    /// `"def"`
    Quoted(String),
    /// Another rule, or a token such as `NAME`.
    Named(String),
    /// One thing after the other.
    Row(Vec<Form>),
    /// `a | b`; the first is the simplest.
    Either(Vec<Form>),
    /// `[ a ]`
    Maybe(Box<Form>),
    /// `{ a }`
    Repeat(Box<Form>),
}

/// The grammar as pieces of text, without its frame.
pub fn pieces() -> Vec<String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/language/grammar.md");
    let text = fs::read_to_string(path).unwrap();
    let grammar = text.split("```ebnf").nth(1).unwrap().split("```").next().unwrap();

    grammar.split_whitespace().map(str::to_owned).collect()
}

/// The rules by their names.
pub fn rules() -> HashMap<String, Form> {
    let pieces = pieces();

    pieces
        .split(|piece| piece == ";")
        .filter(|rule| !rule.is_empty())
        .map(|rule| {
            assert_eq!(rule[1], "=", "{rule:?}");
            let mut rest = &rule[2..];
            (rule[0].clone(), either(&mut rest))
        })
        .collect()
}

/// Reads ways with `|` between them, up to a closing bracket.
fn either(rest: &mut &[String]) -> Form {
    let mut ways = vec![Vec::new()];

    while let Some((piece, after)) = rest.split_first() {
        if [")", "]", "}"].contains(&piece.as_str()) {
            break;
        }
        *rest = after;

        let form = match piece.as_str() {
            "|" => {
                ways.push(Vec::new());
                continue;
            }

            "(" => inside(rest),
            "[" => Form::Maybe(Box::new(inside(rest))),
            "{" => Form::Repeat(Box::new(inside(rest))),

            quoted if quoted.starts_with('"') => Form::Quoted(quoted.trim_matches('"').to_owned()),
            name => Form::Named(name.to_owned()),
        };
        ways.last_mut().unwrap().push(form);
    }

    Form::Either(ways.into_iter().map(Form::Row).collect())
}

/// Reads what stands in brackets, and the closing one.
fn inside(rest: &mut &[String]) -> Form {
    let form = either(rest);
    *rest = &rest[1..];
    form
}
