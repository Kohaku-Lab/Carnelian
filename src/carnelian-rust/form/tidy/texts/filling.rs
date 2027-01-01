//! Values that stand right in the template that says them.

use std::collections::HashSet;

use crate::form::inline::{does, Does};
use crate::form::rust::{Expr, Helper};
use crate::form::tidy::texts::waiting::stays;

/// Puts texts that stand in the program, and templates of their own, where a template has a hole for them.
pub fn fills(template: &mut String, args: &mut Vec<Expr>, fixed: &HashSet<String>) {
    let mut parts = holes(template);
    if parts.len() != args.len() * 2 + 1 {
        return;
    }

    let mut at = 0;
    while at < args.len() {
        let found = said_by(&args[at], &args[at + 1..], fixed);
        let is_whole = parts[at * 2 + 1] == "{}";
        if is_whole {
            if let Some(value) = scalar(&args[at]) {
                args[at] = value;
            }
        }

        let fits = |(said, inner): &(String, Vec<Expr>)| holes(said).len() == inner.len() * 2 + 1;
        let Some((said, inner)) = found.filter(|found| is_whole && fits(found)) else {
            at += 1;
            continue;
        };

        let whole = format!("{}{said}{}", parts[at * 2], parts[at * 2 + 2]);
        parts.splice(at * 2..at * 2 + 3, holes(&whole));
        args.splice(at..=at, inner);
    }
    *template = parts.concat();
}

/// The template and the values of something that can stand in another template, before the ones `behind` it.
fn said_by(arg: &Expr, behind: &[Expr], fixed: &HashSet<String>) -> Option<(String, Vec<Expr>)> {
    match arg {
        Expr::Text(text) => Some((text.replace('{', "{{").replace('}', "}}"), Vec::new())),

        // It says something before the others are worked out, which must not change that.
        Expr::Format { prints: false, template, args } => {
            let is_quiet = behind.iter().all(|arg| does(arg) <= Does::Looks);
            let stays = |arg: &Expr| stays(arg, behind, fixed);
            (is_quiet || args.iter().all(stays)).then(|| (template.clone(), args.clone()))
        }

        // A copy, which nobody needs where the text itself is still there.
        Expr::Method { on, name, args } if name == "to_owned" && args.is_empty() => {
            stays(on, behind, fixed).then(|| ("{}".to_owned(), vec![(**on).clone()]))
        }
        _ => None,
    }
}

/// A call without arguments.
pub fn asked<'a>(value: &'a Expr, method: &str) -> Option<&'a Expr> {
    match value {
        Expr::Method { on, name, args } if name == method && args.is_empty() => Some(on),
        _ => None,
    }
}

/// A scalar can be displayed directly in an unadorned hole.
fn scalar(value: &Expr) -> Option<Expr> {
    let part = asked(asked(value, "as_str")?, "to_string")?;
    match part {
        Expr::Help { helper: Helper::BoolText, .. } => Some(part.clone()),
        _ => None,
    }
}

/// A template as what it says and its holes, by turns. The first and the last are what it says.
fn holes(template: &str) -> Vec<String> {
    let mut parts = vec![String::new()];
    let mut all = template.chars().peekable();

    while let Some(one) = all.next() {
        let is_twice = matches!(one, '{' | '}') && all.peek() == Some(&one);
        match one {
            '{' if !is_twice => {
                let inside: String = all.by_ref().take_while(|one| *one != '}').collect();
                parts.push(format!("{{{inside}}}"));
                parts.push(String::new());
            }

            one => {
                if let Some(said) = parts.last_mut() {
                    said.push(one);
                    said.extend(is_twice.then(|| all.next()).flatten());
                }
            }
        }
    }
    parts
}
