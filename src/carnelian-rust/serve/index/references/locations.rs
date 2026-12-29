//! References and highlights for the declaration at the cursor.

use std::path::PathBuf;

use crate::imports::Json;
use crate::serve::index::files::{Index, Page};
use crate::serve::index::lookup::Target;
use crate::serve::messages::{object, text};
use crate::serve::places::{offset, range};
use crate::source::Span;
use crate::syntax::Kind;

/// A declaration in the original source, before aliases or inheritance.
struct Declaration<'a> {
    page: &'a Page,
    span: Span,
    local: bool,
}

impl Index {
    /// Find uses in the document or across the workspace.
    pub fn references(
        &self,
        method: &str,
        address: &str,
        params: &Json,
        roots: &[PathBuf],
    ) -> Option<Json> {
        let page = self.page(address)?;
        let at = offset(&page.file, params.get("position"))?;
        let (index, _, _) = page.word(at)?;
        let target = match self.resolve(page, index)? {
            Target::Item(source, symbol) => {
                Declaration { page: source, span: symbol.name.span, local: false }
            }
            Target::Local(var) => Declaration { page, span: var.name.span, local: true },
        };

        let highlight = method == "textDocument/documentHighlight";
        let include = highlight || params.get("context").get("includeDeclaration").is_true();
        let mut found = Vec::new();

        let mut collect = |source: &Page| {
            for span in self.occurrences(source, &target) {
                if !include && source.uri == target.page.uri && span == target.span {
                    continue;
                }

                let place = range(&source.file, span);
                found.push(if highlight {
                    object([("range", place)])
                } else {
                    object([("uri", text(&source.uri)), ("range", place)])
                });
            }
        };

        if highlight || target.local {
            collect(page);
        } else {
            self.pages.values().for_each(&mut collect);
            self.importers(target.page, roots, collect);
        }
        Some(Json::List(found))
    }

    /// The tokens whose resolved declaration is the requested one.
    fn occurrences(&self, page: &Page, target: &Declaration) -> Vec<Span> {
        let mut found = Vec::new();
        let name = &target.page.file.text[target.span.start..target.span.end];
        let imports = page.imports.iter().flat_map(|import| &import.names);
        let aliases: Vec<_> =
            imports.filter(|one| one.name.text == name).map(|one| &one.known_as().text).collect();

        for (index, token) in page.tokens.iter().enumerate() {
            let Kind::Word(word) = &token.kind else { continue };
            if word != name && !aliases.contains(&word) {
                continue;
            }
            if target.local {
                if page.typed.bindings.get(&token.span.start) == Some(&target.span.start) {
                    found.push(token.span);
                }
                continue;
            }

            if let Some(Target::Item(source, item)) = self.resolve(page, index) {
                if source.uri == target.page.uri && item.name.span == target.span {
                    found.push(token.span);
                }
            }
        }
        found
    }
}
