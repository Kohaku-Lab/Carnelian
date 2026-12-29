//! The active call and its parameter while the caller is still typing.

use super::declarations::Symbol;
use super::files::{Index, Page};
use super::lookup::Target;
use crate::imports::Json;
use crate::serve::messages::{object, text};
use crate::syntax::{Kind, Token};

impl Index {
    /// Describe the innermost call containing the cursor.
    pub fn signature(&self, page: &Page, at: usize) -> Option<Json> {
        let end = page.tokens.partition_point(|token| token.span.start < at);
        let tokens = &page.tokens[..end];
        let (open, index, keyword) = active(tokens)?;
        let callee = function(tokens, open)?;
        let Target::Item(_, symbol) = self.resolve(page, callee)? else { return None };
        let (label, params) = signature(symbol)?;
        let current = keyword.and_then(|key| params.iter().position(|p| parameter_name(p) == key));
        let current = current.unwrap_or_else(|| positional(params, index));

        let labels = params.iter().map(|label| object([("label", text(label))])).collect();
        let signature = object([
            ("label", text(label)),
            ("parameters", Json::List(labels)),
            ("documentation", text(&symbol.doc)),
        ]);
        Some(object([
            ("signatures", Json::List(vec![signature])),
            ("activeSignature", Json::Number(0.0)),
            ("activeParameter", Json::Number(current as f64)),
        ]))
    }
}

/// Skip the explicit type arguments of `f[T](...)`.
pub(super) fn function(tokens: &[Token], open: usize) -> Option<usize> {
    let mut at = open.checked_sub(1)?;
    if tokens[at].kind == Kind::Mark("]") {
        let mut depth = 1;

        while depth > 0 {
            at = at.checked_sub(1)?;
            match tokens[at].kind {
                Kind::Mark("]") => depth += 1,
                Kind::Mark("[") => depth -= 1,
                _ => {}
            }
        }
        at = at.checked_sub(1)?;
    }
    Some(at)
}

/// Count arguments at the current bracket depth and remember a name before `=`.
pub(super) fn active(tokens: &[Token]) -> Option<(usize, usize, Option<&str>)> {
    let mut stack = Vec::new();
    for (at, token) in tokens.iter().enumerate() {
        match &token.kind {
            Kind::Mark("(" | "[" | "{") => stack.push((at, 0, None)),
            Kind::Mark(")" | "]" | "}") => {
                stack.pop();
            }

            Kind::Mark(",") => {
                if let Some((_, index, keyword)) = stack.last_mut() {
                    *index += 1;
                    *keyword = None;
                }
            }

            Kind::Mark("=") if at > 0 => {
                if let (Some((_, _, key)), Kind::Word(name)) =
                    (stack.last_mut(), &tokens[at - 1].kind)
                {
                    *key = Some(name.as_str());
                }
            }
            Kind::Newline => stack.clear(),
            _ => {}
        }
    }
    stack.into_iter().rev().find(|(at, _, _)| tokens[*at].kind == Kind::Mark("("))
}

/// A constructor, function or bound method with no implicit receiver in the argument list.
fn signature(symbol: &Symbol) -> Option<(String, &[String])> {
    let parameters = &symbol.params;
    let name = &symbol.name.text;

    match symbol.kind {
        12 | 22 => Some((symbol.detail.clone(), parameters)),
        6 => {
            let (head, args) = symbol.detail.split_once('(')?;
            let args = ["self", "cls", "mutable self"]
                .into_iter()
                .find_map(|word| {
                    args.strip_prefix(word).filter(|rest| rest.starts_with([',', ')']))
                })
                .map_or(args, |rest| rest.trim_start_matches(", "));
            Some((format!("{head}({args}"), parameters))
        }

        5 | 23 => {
            let init = symbol.members.iter().find(|m| m.name.text == "__init__");
            let params = init.map_or(parameters, |method| &method.params);
            Some((format!("{name}({})", params.join(", ")), params))
        }
        _ => None,
    }
}

/// The name before the colon, without a passing mode or star.
fn parameter_name(param: &str) -> &str {
    let name = param.split(':').next().unwrap_or_default();
    name.split_whitespace().last().unwrap_or_default().trim_start_matches('*')
}

/// The parameter that receives this positional argument, including repeated `*items`.
fn positional(params: &[String], index: usize) -> usize {
    let last = params
        .iter()
        .position(|p| p.starts_with('*'))
        .unwrap_or_else(|| params.len().saturating_sub(1));
    index.min(last)
}
