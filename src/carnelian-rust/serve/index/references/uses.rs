//! Resolve a call's keyword arguments and the source tokens belonging to a rename.

use super::family::Family;
use crate::serve::index::declarations::Symbol;
use crate::serve::index::files::{Index, Page};
use crate::serve::index::lookup::Target;
use crate::serve::index::signature::{active, function};
use crate::source::Span;
use crate::syntax::Kind;

impl Index {
    /// Resolve the parameter named at the call site, including a constructor's fields.
    fn keyword<'a>(&'a self, page: &'a Page, i: usize) -> Option<(&'a Page, Target<'a>)> {
        let tokens = &page.tokens;
        let Kind::Word(name) = &tokens[i].kind else { return None };
        let (open, _, _) = active(&tokens[..i])?;
        let callee = function(tokens, open)?;
        let Target::Item(source, item) = self.resolve(page, callee)? else { return None };

        let (source, method) = if matches!(item.kind, 5 | 23) {
            let members = self.members_of(source, &item.name.text);
            match members.iter().find(|(_, m)| m.name.text == "__init__") {
                Some(&(p, init)) => (p, init),
                None => {
                    let (p, field) =
                        members.into_iter().find(|(_, m)| m.kind == 8 && m.name.text == *name)?;

                    return Some((p, Target::Item(p, field)));
                }
            }
        } else {
            (source, item)
        };

        let parameter = method.arguments.iter().find(|one| one.text == *name)?;
        let local = source.typed.locals.get(&parameter.span.start)?;
        Some((source, Target::Local(local)))
    }

    /// Find the declaration at an ordinary use or at the name before a keyword argument's `=`.
    pub(super) fn target_at<'a>(
        &'a self,
        page: &'a Page,
        i: usize,
    ) -> Option<(&'a Page, Target<'a>)> {
        let tokens = &page.tokens;
        if i > 0
            && matches!(tokens[i - 1].kind, Kind::Mark("(" | ","))
            && tokens.get(i + 1).is_some_and(|t| t.kind == Kind::Mark("="))
        {
            return self.keyword(page, i);
        }

        let target = self.resolve(page, i)?;
        let source = match target {
            Target::Local(_) => page,
            Target::Item(source, _) => source,
        };
        Some((source, target))
    }

    /// The declaration of the current class's parent method in `super().method(...)`.
    pub(in crate::serve::index) fn super_method<'a>(
        &'a self,
        page: &'a Page,
        i: usize,
    ) -> Option<(&'a Page, &'a Symbol)> {
        let token = &page.tokens[i];
        let Kind::Word(name) = &token.kind else { return None };
        let class = page
            .symbols
            .iter()
            .find(|s| s.extent.start <= token.span.start && token.span.end <= s.extent.end)?;
        let members = self.members_of(page, class.bases.first()?);
        members.into_iter().find(|(_, m)| m.name.text == *name)
    }
}

impl Family {
    /// The source spans for this declaration, keeping explicit import aliases intact.
    pub fn occurrences(&self, index: &Index, page: &Page) -> Result<Vec<Span>, String> {
        let mut spans = Vec::new();
        for (i, token) in page.tokens.iter().enumerate() {
            if token.kind == Kind::Mark("**") && self.is_unpack(page, i) {
                return Err(
                    "An unpacked argument may supply this name. Write it explicitly first.".into(),
                );
            }
            let Kind::Word(word) = &token.kind else { continue };
            if *word != self.old {
                continue;
            }

            let Some((source, target)) = index.target_at(page, i) else { continue };
            let declared = match target {
                Target::Local(var) => var.name.span,
                Target::Item(_, item)
                    if item.kind != 6 && item.kind != 8 && page.alias_use(word, token.span) =>
                {
                    continue
                }
                Target::Item(_, item) => item.name.span,
            };

            if self.contains(source, declared) {
                spans.push(token.span);
            }
        }
        Ok(spans)
    }

    /// Whether a call may hide a keyword name inside a dictionary.
    fn is_unpack(&self, page: &Page, i: usize) -> bool {
        if !self.keyword {
            return false;
        }
        i > 0
            && matches!(page.tokens[i - 1].kind, Kind::Mark("(" | ","))
            && active(&page.tokens[..i]).is_some()
    }
}

impl Page {
    /// A name bound by `as` is independent of the spelling in its defining file.
    fn alias_use(&self, word: &str, span: Span) -> bool {
        self.imports.iter().flat_map(|i| &i.names).any(|n| {
            n.alias.as_ref().is_some_and(|alias| alias.text == word && n.name.span != span)
        })
    }
}
