//! Edits for diagnostics in the selected range.

use super::files::Page;
use crate::diagnostics::{Diagnostic, Edit, Repair};
use crate::imports::Json;
use crate::serve::messages::{object, text};
use crate::serve::places::{offset, range, shown};
use crate::source::{SourceFile, Span};
use crate::syntax;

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
                let Some(edit) = &repair.edit else { continue };
                if !self.applicable(edit) {
                    continue;
                }

                actions.push(self.action(diagnostic, repair, edit));
            }
        }
        Json::List(actions)
    }

    /// An edit as the editor gets it.
    fn action(&self, diagnostic: &Diagnostic, repair: &Repair, edit: &Edit) -> Json {
        let change = |(span, new): &(Span, String)| {
            object([("range", range(&self.file, *span)), ("newText", text(new))])
        };
        let all = edit.changes.iter().map(change).collect();
        let changes = object([(self.uri.as_str(), Json::List(all))]);

        object([
            ("title", text(format!("{}: {}", repair.means, repair.write))),
            ("kind", text("quickfix")),
            ("isPreferred", Json::Bool(edit.keeps)),
            ("diagnostics", Json::List(vec![shown(&self.file, diagnostic)])),
            ("edit", object([("changes", changes)])),
        ])
    }

    /// An edit is offered where the file can still be read with it.
    fn applicable(&self, edit: &Edit) -> bool {
        let count = |text: &str| {
            let file = SourceFile::new(self.file.name.clone(), text);
            syntax::parse(&file).1.len()
        };
        edit.apply(&self.file.text).is_some_and(|new| count(&new) <= count(&self.file.text))
    }
}
