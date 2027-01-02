//! Bind the guarded Python math module to the embedded library, not to a file on disk.

use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::tree::{
    visit_function, Expr, ExprKind, Import, Imported, Item, Name, Origin, VisitMut,
};

/// Words with a special meaning only in Carnelian can be ordinary Python names.
pub fn identifiers(tokens: &mut [crate::syntax::Token]) {
    let mut prefix = String::from("python_name_");
    while tokens
        .iter()
        .any(|t| matches!(&t.kind, crate::syntax::Kind::Word(w) if w.starts_with(&prefix)))
    {
        prefix.push('_');
    }

    for token in tokens {
        if let crate::syntax::Kind::Word(word) = &mut token.kind {
            if matches!(
                word.as_str(),
                "stop" | "mutable" | "own" | "view" | "fallback" | "together"
            ) {
                word.insert_str(0, &prefix);
            }
        }
    }
}

impl Parser {
    /// The caller verified this binding against the live module, including each used attribute.
    pub fn python_math(&mut self) -> Parsed<Name> {
        let mut name = self.name("math")?;
        if name.text != "math" {
            return self.fail_here("only math can be imported here");
        }
        if self.eat_word("as") {
            name = self.name("the local name")?;
        }
        self.end_line()?;
        Ok(name)
    }
}

/// Resolve qualified names without touching strings, comments or unqualified names.
pub fn members(module: Name, items: &mut [Item]) -> Import {
    let path = vec![Name { text: "math".into(), span: module.span }];
    let mut math = Math { module, names: Vec::new() };
    for item in items {
        if let Item::Function(one) = item {
            visit_function(one, &mut math);
        }
    }
    Import { origin: Origin::Std, path, names: math.names }
}

/// A single verified module binding. Synthetic names cannot be spelled in Python.
struct Math {
    module: Name,
    names: Vec<Imported>,
}

impl VisitMut for Math {
    fn expr(&mut self, expr: &mut Expr) {
        let ExprKind::Attribute { of, name } = &expr.kind else { return };
        if of.name() != Some(&self.module.text) {
            return;
        }

        let mut name = name.clone();
        let text = format!("{}::{}", self.module.text, name.text);
        if matches!(name.text.as_str(), "pi" | "tau" | "e") {
            name.text.make_ascii_uppercase();
        }
        if !self.names.iter().any(|one| one.known_as().text == text) {
            let alias = Some(Name { text: text.clone(), span: name.span });
            self.names.push(Imported { name, alias });
        }
        expr.kind = ExprKind::Name(text);
    }
}
