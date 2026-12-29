//! Rename declarations and all their callers in one checked workspace edit.

use std::collections::BTreeMap;
use std::path::PathBuf;

use super::family::Family;
use super::workspace::Workspace;
use crate::diagnostics::Kind as Mistake;
use crate::imports::Json;
use crate::program::Role;
use crate::serve::index::files::{Index, Page};
use crate::serve::index::typed::Local;
use crate::serve::messages::{object, text};
use crate::serve::places::{offset, range};
use crate::source::Span;
use crate::syntax::{lex, Kind, KEYWORDS};
use crate::types::builtins::Function;

/// All the occurrences to change, grouped by source URI.
type Changes = BTreeMap<String, Vec<Span>>;

impl Index {
    /// Identify the requested binding, gather its uses and check the proposed source before returning edits.
    pub fn rename(
        &self,
        address: &str,
        params: &Json,
        prepare: bool,
        roots: &[PathBuf],
    ) -> Result<Json, String> {
        let page = self.page(address).ok_or("Open the source file first.")?;
        let at = offset(&page.file, params.get("position")).ok_or("Select a name.")?;
        let (i, name, span) = page.word(at).ok_or("Select a name.")?;
        let new = params.get("newName").text();
        if !prepare && !valid(new) {
            return Err(format!("`{new}` is not an available Carnelian name."));
        }

        if let Some(site) = page.typed.bindings.get(&span.start) {
            let var = &page.typed.locals[site];
            if matches!(var.role, Role::Local | Role::Item) && var.name.text == name {
                return self.local_edit(page, var, span, new, prepare);
            }
        }

        if roots.is_empty() {
            return Err("Open the project folder to find every caller.".into());
        }
        let workspace = Workspace::gather(self, page, roots)?;
        let before = Self::validated(&workspace.texts)?;
        let family = before.family(address, i)?;
        workspace.check_rust(&family.rust_names(if prepare { "" } else { new }))?;

        if family.old != name {
            return Err(format!(
                "This is an import alias. Rename `{}` at its definition.",
                family.old
            ));
        }

        let places = before.places(&family)?;
        if prepare {
            return Ok(range(&page.file, span));
        }
        if name.starts_with('_') != new.starts_with('_') || new.starts_with("__") {
            return Err("A rename must keep the same visibility.".into());
        }

        let mut updated = workspace.texts;
        let edits = before.edits(&places, new, &mut updated)?;
        let after = Self::validated(&updated)?;
        let renamed = after.family(address, i)?;
        if renamed.old != new
            || after.positions(&after.places(&renamed)?) != before.positions(&places)
        {
            return Err(format!("`{new}` would change which declaration a name refers to."));
        }
        Ok(edits)
    }

    /// Check each file with the same unsaved sources as its callers.
    fn validated(texts: &BTreeMap<String, String>) -> Result<Self, String> {
        let index = Index::open(texts);
        for uri in texts.keys() {
            let page = index.page(uri).ok_or("Cannot find a source file.")?;
            page.validate()?;
        }
        Ok(index)
    }

    /// The declaration family at this source token.
    fn family(&self, uri: &str, i: usize) -> Result<Family, String> {
        let page = self.page(uri).ok_or("Open the source file first.")?;
        let (source, target) =
            self.target_at(page, i).ok_or("Cannot identify the declaration of this name.")?;
        if !source.uri.starts_with("file:") {
            return Err("A standard library declaration is read-only.".into());
        }
        Family::new(self, source, target)
    }

    /// All source locations for this declaration and its overrides.
    fn places(&self, family: &Family) -> Result<Changes, String> {
        let mut all = Changes::new();
        for page in self.pages.values().filter(|page| page.uri.starts_with("file:")) {
            let spans = family.occurrences(self, page)?;
            if !spans.is_empty() {
                all.insert(page.uri.clone(), spans);
            }
        }

        for (uri, start) in &family.sites {
            if !all.get(uri).is_some_and(|spans| spans.iter().any(|s| s.start == *start)) {
                return Err("Cannot locate every declaration in the workspace.".into());
            }
        }
        Ok(all)
    }

    /// Token numbers stay the same when only the spelling of a name changes.
    fn positions(&self, changes: &Changes) -> Vec<(String, usize)> {
        let mut found = Vec::new();
        for (uri, spans) in changes {
            let Some(page) = self.page(uri) else { continue };
            for span in spans {
                let at = page.tokens.partition_point(|token| token.span.start < span.start);
                found.push((uri.clone(), at));
            }
        }
        found
    }

    /// Prepare replacements in memory and express the same edits in editor coordinates.
    fn edits(
        &self,
        places: &Changes,
        new: &str,
        updated: &mut BTreeMap<String, String>,
    ) -> Result<Json, String> {
        let mut changes = Vec::new();
        for (uri, spans) in places {
            let page = self.page(uri).ok_or("Cannot find a source file.")?;
            let source = updated.get_mut(uri).ok_or("A use lies outside the workspace.")?;
            for span in spans.iter().rev() {
                source.replace_range(span.start..span.end, new);
            }
            changes.push((uri.as_str(), page.edits(spans, new)));
        }
        Ok(object([("changes", object(changes))]))
    }

    /// A local binding whose uses all belong to a single function.
    fn local_edit(
        &self,
        page: &Page,
        var: &Local,
        span: Span,
        new: &str,
        prepare: bool,
    ) -> Result<Json, String> {
        let places = page.editable(var)?;
        if prepare {
            return Ok(range(&page.file, span));
        }
        if self.global(page, new).is_some() || page.conflicts(var.scope, new) {
            return Err(format!("`{new}` is already in use here."));
        }

        let mut texts: BTreeMap<_, _> = self
            .pages
            .values()
            .filter(|p| p.checked)
            .map(|p| (p.uri.clone(), p.file.text.clone()))
            .collect();
        let edits = self.edits(&Changes::from([(page.uri.clone(), places)]), new, &mut texts)?;
        let index = Index::open(&texts);
        index.page(&page.uri).ok_or("Cannot find a source file.")?.validate()?;
        Ok(edits)
    }
}

impl Page {
    /// Reject partial analysis or a file with errors.
    fn validate(&self) -> Result<(), String> {
        if !self.checked || self.diagnostics.iter().any(|one| one.kind != Mistake::Warning) {
            return Err(format!(
                "Cannot rename: {} does not pass check. Fix its errors first.",
                self.file.name
            ));
        }
        Ok(())
    }

    /// Replace each of these words without touching surrounding text.
    fn edits(&self, spans: &[Span], new: &str) -> Json {
        let edits = spans
            .iter()
            .map(|span| object([("range", range(&self.file, *span)), ("newText", text(new))]));
        Json::List(edits.collect())
    }

    /// Refuse a partial edit when another binding, a keyword argument or unchecked code uses this name.
    fn editable(&self, local: &Local) -> Result<Vec<Span>, String> {
        let scope = local.scope;
        let inside = |span: Span| scope.start <= span.start && span.start < scope.end;
        self.validate()?;

        let mut found = Vec::new();
        for (i, token) in self.tokens.iter().enumerate() {
            if !inside(token.span) {
                continue;
            }
            match &token.kind {
                Kind::Rust(_) => return Err("A rust: block may use this name.".into()),
                Kind::Word(word) if word == &local.name.text => {}
                _ => continue,
            }

            if i > 0 && self.tokens[i - 1].kind == Kind::Mark(".") {
                continue;
            }
            if self.typed.bindings.get(&token.span.start) != Some(&local.name.span.start) {
                return Err("Cannot identify every use of this local.".into());
            }
            found.push(token.span);
        }
        Ok(found)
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
