//! Local renames whose declaration and every occurrence are known to the checker.

use crate::diagnostics::Kind as Mistake;
use crate::imports::Json;
use crate::program::Role;
use crate::serve::index::files::{Index, Page};
use crate::serve::index::typed::Local;
use crate::serve::messages::{object, text};
use crate::serve::places::range;
use crate::source::Span;
use crate::syntax::{lex, Kind, KEYWORDS};
use crate::types::builtins::Function;

impl Index {
    /// Prepare a local rename or return the complete workspace edit.
    pub fn rename(&self, page: &Page, at: usize, method: &str, params: &Json) -> Option<Json> {
        let (_, name, span) = page.word(at)?;
        let site = page.typed.bindings.get(&span.start)?;
        let binding = page.typed.locals.get(site)?;
        if binding.name.text != name || !matches!(binding.role, Role::Local | Role::Item) {
            return None;
        }

        let places = page.editable(binding)?;
        if method == "textDocument/prepareRename" {
            return Some(range(&page.file, span));
        }
        let new = params.get("newName").text();
        if !valid(new) || self.global(page, new).is_some() || page.conflicts(binding.scope, new) {
            return None;
        }

        let edits = places
            .into_iter()
            .map(|span| object([("range", range(&page.file, span)), ("newText", text(new))]));
        let changes = object([(page.uri.as_str(), Json::List(edits.collect()))]);
        Some(object([("changes", changes)]))
    }
}

impl Page {
    /// Refuse a partial edit when another binding, a keyword argument or unchecked code uses this name.
    fn editable(&self, local: &Local) -> Option<Vec<Span>> {
        let scope = local.scope;
        let inside = |span: Span| scope.start <= span.start && span.start < scope.end;
        if self.diagnostics.iter().any(|one| one.kind == Mistake::Syntax || inside(one.span)) {
            return None;
        }

        let mut found = Vec::new();
        for (i, token) in self.tokens.iter().enumerate() {
            if !inside(token.span) {
                continue;
            }
            match &token.kind {
                Kind::Rust(_) => return None,
                Kind::Word(word) if word == &local.name.text => {}
                _ => continue,
            }

            if i > 0 && self.tokens[i - 1].kind == Kind::Mark(".") {
                continue;
            }
            if self.typed.bindings.get(&token.span.start) != Some(&local.name.span.start) {
                return None;
            }
            found.push(token.span);
        }
        found.contains(&local.name.span).then_some(found)
    }

    /// A rename must not capture a name already in use in this function.
    fn conflicts(&self, scope: Span, new: &str) -> bool {
        self.tokens.iter().any(|token| {
            scope.start <= token.span.start
                && token.span.start < scope.end
                && matches!(&token.kind, Kind::Word(word) if word == new)
        })
    }
}

/// A single Carnelian identifier, not a keyword, wildcard, receiver or built-in.
fn valid(new: &str) -> bool {
    if matches!(new, "_" | "self" | "cls" | "view" | "distinct")
        || KEYWORDS.contains(&new)
        || Function::named(new).is_some()
    {
        return false;
    }
    let (tokens, errors) = lex(new);
    errors.is_empty()
        && matches!(tokens.first().map(|t| &t.kind), Some(Kind::Word(word)) if word == new)
}
