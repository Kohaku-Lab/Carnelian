//! Names available in an expression, after a dot and in a standard import.

use std::collections::BTreeMap;

use super::declarations::{symbols, Symbol};
use super::files::{Index, Page};
use crate::imports::Json;
use crate::serve::messages::{object, text};
use crate::syntax::{parse, Kind, KEYWORDS};
use crate::types::builtins::{Function, Method};

/// One completion per spelling, nearest declaration first.
#[derive(Default)]
struct Suggestions(BTreeMap<String, Json>);

impl Suggestions {
    /// Offer a name with its LSP completion kind and description.
    fn add(&mut self, label: &str, kind: u8, detail: &str) {
        self.0.entry(label.to_owned()).or_insert_with(|| {
            object([
                ("label", text(label)),
                ("kind", Json::Number(kind.into())),
                ("detail", text(detail)),
            ])
        });
    }

    /// A function, type or member in the program.
    fn symbol(&mut self, symbol: &Symbol) {
        let kind = match symbol.kind {
            6 => 2,
            12 => 3,
            8 => 5,
            5 | 23 => 7,
            11 => 8,
            10 => 13,
            22 => 20,
            _ => 21,
        };
        self.add(&symbol.name.text, kind, &symbol.detail);
    }

    /// Names starting with the part the editor has already sent.
    fn matching(self, prefix: &str) -> Json {
        let found = self.0.into_iter().filter(|(word, _)| word.starts_with(prefix));
        Json::List(found.map(|(_, item)| item).collect())
    }
}

impl Index {
    /// Complete the last word of an incomplete line.
    pub fn completion(&self, page: &Page, at: usize) -> Json {
        let line = page.file.text[..at].rsplit('\n').next().unwrap_or_default().trim_start();
        let prefix =
            line.rsplit(|c: char| !(c == '_' || c.is_alphanumeric())).next().unwrap_or_default();
        let before = &line[..line.len() - prefix.len()];
        let mut found = Suggestions::default();

        if let Some(module) = before.strip_prefix("from std.") {
            standard(&mut found, module);
        } else if before.trim_end().ends_with('.') {
            let end = at - prefix.len();
            let dot = page.tokens.partition_point(|token| token.span.start < end);
            if dot > 0 && page.tokens[dot - 1].kind == Kind::Mark(".") {
                self.members(&mut found, page, dot - 1);
            }
        } else {
            self.names(&mut found, page, at);
        }
        found.matching(prefix)
    }

    /// Locals in scope, declarations, imported names, built-ins and keywords.
    fn names(&self, found: &mut Suggestions, page: &Page, at: usize) {
        for (_, local) in page.typed.locals.range(..=at).rev() {
            if local.scope.end >= at {
                found.add(&local.name.text, 6, &page.typed.numbers.shown(&local.ty));
            }
        }
        for one in &page.symbols {
            found.symbol(one);
        }

        for name in page.imports.iter().flat_map(|import| &import.names) {
            let known = &name.known_as().text;
            let detail = self.global(page, known).map_or("", |(_, item)| item.detail.as_str());
            found.add(known, 9, detail);
        }
        for (name, _) in Function::ALL {
            found.add(name, 3, "built-in");
        }
        for word in KEYWORDS {
            found.add(word, 14, "keyword");
        }
    }

    /// Methods and fields of the receiving type, including inherited declarations.
    fn members(&self, found: &mut Suggestions, page: &Page, dot: usize) {
        let Some(left) = dot.checked_sub(1).map(|i| &page.tokens[i]) else { return };
        let span = left.span;
        let local = page.local(span.start, &page.file.text[span.start..span.end]);
        let ty = page.typed.receivers.get(&span.end).or_else(|| local.map(|l| &l.ty));
        if let Some(ty) = ty {
            for (name, _) in Method::of(ty) {
                found.add(name, 2, &page.typed.numbers.shown(ty));
            }
        }

        let Some(name) = page.receiver(dot) else { return };
        for (source, member) in self.members_of(page, &name) {
            if page.uri == source.uri || !member.name.text.starts_with('_') {
                found.symbol(member);
            }
        }
    }
}

/// A standard module path or the public declarations of one module.
fn standard(found: &mut Suggestions, before: &str) {
    if let Some((module, _)) = before.split_once(" import ") {
        if let Some(file) = crate::stdlib::source(&module.replace('.', "/")) {
            for one in symbols(&file, &parse(&file).0) {
                if !one.name.text.starts_with('_') {
                    found.symbol(&one);
                }
            }
        }
        return;
    }

    for path in crate::stdlib::paths() {
        let path = path.replace('/', ".");
        if let Some(rest) = path.strip_prefix(before) {
            if let Some(name) = rest.split('.').next() {
                found.add(name, 9, "standard library");
            }
        }
    }
}
