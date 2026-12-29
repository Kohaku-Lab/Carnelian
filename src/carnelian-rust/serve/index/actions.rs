//! Edits for diagnostics in the selected range.

use super::files::Page;
use crate::imports::Json;
use crate::serve::messages::{object, text};
use crate::serve::places::{offset, range, shown};
use crate::source::Span;

impl Page {
    /// Offer concrete edits for current diagnostics, leaving templates as advice.
    pub fn actions(&self, params: &Json) -> Json {
        let selected = params.get("range");
        let here = |key| offset(&self.file, selected.get(key));
        let (Some(start), Some(end)) = (here("start"), here("end")) else {
            return Json::List(Vec::new());
        };
        let mut actions = Vec::new();

        for diagnostic in &self.diagnostics {
            if diagnostic.span.end < start || end < diagnostic.span.start {
                continue;
            }
            for repair in &diagnostic.repairs {
                let Some((span, replacement)) = &repair.edit else { continue };
                if !self.applicable(*span, replacement) {
                    continue;
                }

                let change =
                    object([("range", range(&self.file, *span)), ("newText", text(replacement))]);
                let changes = object([(self.uri.as_str(), Json::List(vec![change]))]);
                actions.push(object([
                    ("title", text(format!("{}: {}", repair.means, repair.write))),
                    ("kind", text("quickfix")),
                    ("diagnostics", Json::List(vec![shown(&self.file, diagnostic)])),
                    ("edit", object([("changes", changes)])),
                ]));
            }
        }
        Json::List(actions)
    }

    /// The checker must refer to the same spelling in this file.
    fn applicable(&self, span: Span, replacement: &str) -> bool {
        let Some(old) = self.file.text.get(span.start..span.end) else { return false };
        if old.is_empty() {
            return self.typed.locals.contains_key(&span.start);
        }
        replacement.starts_with(&format!("({old} or "))
    }
}
