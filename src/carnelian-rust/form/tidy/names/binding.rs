//! Every name that a function gives to something, with the lines that can say it.

use std::collections::HashSet;

use crate::form::cases::{said_once_in, with_word};
use crate::form::rust::{Expr, Stmt, StmtKind};
use crate::form::tidy::going::rename;

/// A name, and what is known about the thing that has it.
pub struct Given<'a> {
    pub name: &'a str,
    /// The value that it stands for, or that it comes out of.
    pub value: Option<&'a Expr>,
    pub ty: Option<&'a str>,
    /// Whether it is one after the other of what is in the value.
    pub is_item: bool,
    /// The field that a pattern takes it from.
    pub field: Option<&'a str>,
    /// The other words of its pattern.
    pub beside: HashSet<String>,
    /// The lines before it in its block.
    pub before: &'a [Stmt],
}

impl<'a> Given<'a> {
    /// A name of which nothing else is known.
    fn new(name: &'a str) -> Self {
        Self {
            name,
            value: None,
            ty: None,
            is_item: false,
            field: None,
            beside: HashSet::new(),
            before: &[],
        }
    }
}

/// Gives another name for something, which none of the lines behind it may say already.
pub type Choose<'c> = dyn FnMut(&Given, &mut [Stmt]) -> Option<String> + 'c;

/// Lets something choose each name anew, from the outside to the inside.
pub fn each_name(lines: &mut [Stmt], choose: &mut Choose) {
    for at in 0..lines.len() {
        in_line(&mut lines[at], choose);

        let (before, rest) = lines.split_at_mut(at);
        let Some((line, after)) = rest.split_first_mut() else { continue };
        for old in names_of(&line.kind) {
            let given = Given { before: &*before, ..given_by(&line.kind, &old) };
            let Some(new) = choose(&given, after) else { continue };
            rename(after, &old, &new);
            renamed(&mut line.kind, &old, &new);
        }
    }
}

/// The names that a line gives to things for the lines behind it.
fn names_of(line: &StmtKind) -> Vec<String> {
    match line {
        StmtKind::Let { name, .. }
        | StmtKind::LetSome { name, .. }
        | StmtKind::Collect { name, .. } => vec![name.clone()],
        StmtKind::LetList { parts, .. } => parts.clone(),
        StmtKind::Match { takes: Some(takes), .. } => {
            taken(takes).map(|(name, _)| name.to_owned()).into_iter().collect()
        }
        _ => Vec::new(),
    }
}

/// The name in `let mut name: ty = `, with its type.
fn taken(takes: &str) -> Option<(&str, Option<&str>)> {
    let text = takes.strip_prefix("let ")?.trim_end().strip_suffix('=')?.trim_end();
    let text = text.strip_prefix("mut ").unwrap_or(text);
    Some(match text.split_once(": ") {
        Some((name, ty)) => (name, Some(ty)),
        None => (text, None),
    })
}

/// What a line says about a name that it gives.
fn given_by<'a>(line: &'a StmtKind, name: &'a str) -> Given<'a> {
    let new = Given::new(name);
    match line {
        StmtKind::Let { value, ty, .. } => {
            Given { value: value.as_ref(), ty: ty.as_deref(), ..new }
        }

        StmtKind::LetSome { value, .. } | StmtKind::Collect { items: value, .. } => {
            Given { value: Some(value), ..new }
        }
        StmtKind::Match { takes: Some(takes), subject, .. } => {
            Given { value: Some(subject), ty: taken(takes).and_then(|(_, ty)| ty), ..new }
        }
        _ => new,
    }
}

/// Lets a line give another name.
fn renamed(line: &mut StmtKind, old: &str, new: &str) {
    match line {
        StmtKind::Let { name, .. } | StmtKind::LetSome { name, .. } => *name = new.to_owned(),
        StmtKind::Collect { name, lines, .. } => {
            *name = new.to_owned();
            rename(lines, old, new);
        }
        StmtKind::LetList { parts, .. } => {
            parts.iter_mut().for_each(|part| *part = with_word(part, old, new));
        }
        StmtKind::Match { takes: Some(takes), .. } => *takes = with_word(takes, old, new),
        _ => {}
    }
}

/// The names that a line gives to what stands below it.
fn in_line(line: &mut Stmt, choose: &mut Choose) {
    match &mut line.kind {
        StmtKind::For { pattern, body, source, .. } => {
            in_pattern(pattern, Some(source), true, body, choose);
        }
        StmtKind::If { condition: Expr::IsLet { pattern: name, value }, body, .. }
        | StmtKind::If { condition: Expr::IsSome { name, value }, body, .. }
        | StmtKind::While { condition: Some(Expr::IsLet { pattern: name, value }), body, .. }
        | StmtKind::While { condition: Some(Expr::IsSome { name, value }), body, .. } => {
            in_pattern(name, Some(value), false, body, choose);
        }

        StmtKind::Match { arms, subject, .. } => {
            for arm in arms.iter_mut().filter(|arm| arm.guard.is_none()) {
                in_pattern(&mut arm.pattern, Some(subject), false, &mut arm.body, choose);
            }
        }
        _ => {}
    }

    line.kind.values_mut().into_iter().for_each(|value| in_value(value, choose));
    line.kind.blocks_mut().into_iter().for_each(|below| each_name(below, choose));
}

/// The names in the lines of a value, and those of the parameters of a function.
fn in_value(value: &mut Expr, choose: &mut Choose) {
    match value {
        Expr::Closure { params, value } => {
            for param in params {
                for_value(param, None, value, choose);
            }
        }

        Expr::Function { params, body, .. } => {
            for param in params {
                in_pattern(param, None, false, body, choose);
            }
        }

        Expr::OrLeave { value, ways, .. } => {
            for (pattern, leaves) in ways {
                for_value(pattern, Some(value), leaves, choose);
            }
        }
        _ => {}
    }

    value.change_lines(|lines| each_name(lines, choose));
    value.all_parts_mut().into_iter().for_each(|part| in_value(part, choose));
}

/// The names in a pattern that is for one value.
fn for_value(pattern: &mut String, from: Option<&Expr>, value: &mut Expr, choose: &mut Choose) {
    let whole = std::mem::replace(value, Expr::Unit);
    let mut line = [Stmt { kind: StmtKind::Last(whole), span: Default::default() }];
    in_pattern(pattern, from, false, &mut line, choose);

    let [line] = line;
    if let StmtKind::Last(made) = line.kind {
        *value = made;
    }
}

/// The names in a pattern, for the lines that it is for.
fn in_pattern(
    pattern: &mut String,
    value: Option<&Expr>,
    is_item: bool,
    body: &mut [Stmt],
    choose: &mut Choose,
) {
    let words = |text: &str| {
        let all = text.split(|one: char| !one.is_alphanumeric() && one != '_');
        all.filter(|word| !word.is_empty()).map(str::to_owned).collect::<HashSet<String>>()
    };

    let mut all: Vec<String> = words(pattern).into_iter().collect();
    all.sort();
    for old in all {
        let mut beside = words(pattern);
        beside.remove(&old);
        let head = pattern.split(&format!(": {old}")).next().unwrap_or_default().to_owned();
        let is_field = head.len() < pattern.len() && pattern.contains('{');
        let field = head.rsplit(|one: char| !one.is_alphanumeric() && one != '_').next();

        let given = Given {
            value: value.filter(|_| !pattern.contains([',', '{'])),
            is_item,
            field: field.filter(|_| is_field),
            beside,
            ..Given::new(&old)
        };
        let Some(new) = choose(&given, body) else { continue };
        rename(body, &old, &new);
        *pattern = said_once_in(&with_word(pattern, &old, &new), &new);
    }
}
