//! Resolve a word in its source file and follow imports and inherited methods.

use super::declarations::{outline, Symbol};
use super::files::{Index, Page};
use super::typed::Local;
use crate::imports::Json;
use crate::serve::messages::{object, text};
use crate::serve::places::{offset, range};
use crate::source::Span;
use crate::syntax::Kind;

/// A declaration in its original file or a binding in one function.
pub enum Target<'a> {
    Local(&'a Local),
    Item(&'a Page, &'a Symbol),
}

impl Page {
    /// The word under or immediately before the cursor.
    pub fn word(&self, at: usize) -> Option<(usize, &str, Span)> {
        let index = self.tokens.partition_point(|token| token.span.end < at);
        self.tokens.iter().enumerate().skip(index).take_while(|(_, t)| t.span.start <= at).find_map(
            |(i, token)| match &token.kind {
                Kind::Word(name) => Some((i, name.as_str(), token.span)),
                _ => None,
            },
        )
    }

    /// The declaration of a local name at this occurrence.
    pub fn local(&self, at: usize, name: &str) -> Option<&Local> {
        let typed = &self.typed;
        if let Some(first) = typed.bindings.get(&at) {
            return typed.locals.get(first);
        }
        typed
            .locals
            .range(..=at)
            .rev()
            .map(|(_, one)| one)
            .find(|one| one.scope.end >= at && one.name.text == name)
    }

    /// The type at the left of a dot, or the class named there.
    pub fn receiver(&self, dot: usize) -> Option<&str> {
        let token = self.tokens.get(dot.checked_sub(1)?)?;
        if let Some(ty) = self.typed.receivers.get(&token.span.end) {
            return Some(ty);
        }
        let Kind::Word(name) = &token.kind else { return None };
        if name == "self" || name == "cls" {
            let at = token.span.start;
            let symbol =
                self.symbols.iter().find(|s| s.extent.start <= at && at <= s.extent.end)?;
            return Some(&symbol.name.text);
        }
        Some(self.local(token.span.start, name).map_or(name.as_str(), |local| &local.ty))
    }
}

impl Index {
    /// The declaration of a file-level name, following a renamed import.
    pub fn global<'a>(&'a self, page: &'a Page, name: &str) -> Option<(&'a Page, &'a Symbol)> {
        if let Some(symbol) = page.symbols.iter().find(|s| s.kind != 19 && s.name.text == name) {
            return Some((page, symbol));
        }

        for import in &page.imports {
            let named =
                import.names.iter().find(|n| n.known_as().text == name || n.name.text == name);
            if let Some(one) = named {
                let other = self.pages.get(&page.imported(import)?)?;
                let symbol = other.symbols.iter().find(|s| s.name.text == one.name.text)?;
                return Some((other, symbol));
            }
        }
        None
    }

    /// A field or method in the type or one of its bases.
    pub fn member<'a>(&'a self, page: &'a Page, ty: &str, name: &str) -> Option<Target<'a>> {
        let ty = ty.split('[').next()?;
        let mut pending = vec![self.global(page, ty)?];
        let mut seen = Vec::new();
        while let Some((source, class)) = pending.pop() {
            let key = (&source.uri, class.name.span);
            if seen.contains(&key) {
                continue;
            }
            seen.push(key);

            let owners = source.symbols.iter().filter(|s| s.name.text == class.name.text);
            if let Some(one) = owners.flat_map(|s| &s.members).find(|s| s.name.text == name) {
                return Some(Target::Item(source, one));
            }
            pending.extend(class.bases.iter().rev().filter_map(|base| self.global(source, base)));
        }
        None
    }

    /// The identity of a name at one token in this file.
    pub fn resolve<'a>(&'a self, page: &'a Page, i: usize) -> Option<Target<'a>> {
        let token = &page.tokens[i];
        let Kind::Word(name) = &token.kind else { return None };
        if i > 0 && page.tokens[i - 1].kind == Kind::Mark(".") {
            return self.member(page, page.receiver(i - 1)?, name);
        }

        if let Some(local) = page.local(token.span.start, name) {
            return Some(Target::Local(local));
        }
        let members = page.symbols.iter().flat_map(|s| &s.members);
        if let Some(member) = members.into_iter().find(|s| s.name.span == token.span) {
            return Some(Target::Item(page, member));
        }
        self.global(page, name).map(|(source, one)| Target::Item(source, one))
    }

    /// A hover, definition or document outline for the editor.
    pub fn query(&self, method: &str, address: &str, params: &Json) -> Option<Json> {
        let page = self.page(address)?;
        if method == "textDocument/documentSymbol" {
            return Some(outline(&page.file, &page.symbols));
        }

        let at = offset(&page.file, params.get("position"))?;
        let (index, name, span) = page.word(at)?;
        let target = self.resolve(page, index)?;
        let (source, declared, signature, doc) = match target {
            Target::Item(source, item) => {
                (source, item.name.span, item.detail.clone(), item.doc.as_str())
            }
            Target::Local(local) => {
                let ty = page.typed.types.get(&span.start).unwrap_or(&local.ty);
                (page, local.name.span, format!("{name}: {ty}"), "")
            }
        };

        if method == "textDocument/definition" {
            return Some(object([
                ("uri", text(&source.uri)),
                ("range", range(&source.file, declared)),
            ]));
        }
        let code = object([("language", text("carnelian")), ("value", text(signature))]);
        let mut contents = vec![code];
        if let Some(first) = doc.lines().next() {
            contents.push(text(first));
        }
        Some(object([("contents", Json::List(contents)), ("range", range(&page.file, span))]))
    }
}
