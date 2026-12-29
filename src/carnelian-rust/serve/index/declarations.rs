//! Source declarations, their signatures and the outline of a document.

use crate::imports::Json;
use crate::serve::messages::{object, text};
use crate::serve::places::range;
use crate::source::{SourceFile, Span};
use crate::syntax::tree::{Const, Function, Item, Module, Name};
use crate::syntax::{write_head, write_param, write_type};

/// One declaration as its author wrote it.
pub struct Symbol {
    pub name: Name,
    pub kind: u8,
    pub extent: Span,
    pub detail: String,
    pub doc: String,
    pub members: Vec<Symbol>,
    pub bases: Vec<String>,
    pub params: Vec<String>,
    pub arguments: Vec<Name>,
    pub contract: bool,
}

impl Symbol {
    /// A named declaration and the text to show for it.
    fn new(name: &Name, kind: u8, detail: String) -> Self {
        Self {
            name: name.clone(),
            kind,
            extent: name.span,
            detail,
            doc: String::new(),
            members: Vec::new(),
            bases: Vec::new(),
            params: Vec::new(),
            arguments: Vec::new(),
            contract: kind == 11,
        }
    }

    /// A function with its original argument modes, views, defaults and errors.
    fn function(function: &Function, kind: u8) -> Self {
        let mut symbol = Self::new(&function.name, kind, write_head(function));
        symbol.doc = function.doc.clone().unwrap_or_default();
        symbol.params = function.params.iter().map(write_param).collect();
        symbol.arguments = function.params.iter().map(|p| p.name.clone()).collect();
        if let Some(last) = function.body.last() {
            symbol.extent.end = last.span.end;
        }
        symbol
    }

    /// A declaration with its fields, variants and methods in source order.
    fn item(file: &SourceFile, item: &Item) -> Self {
        let name = item.name();
        let title = |keyword: &str| format!("{keyword} {}", name.text);

        let mut symbol = match item {
            Item::Class(one) => {
                let (kind, word) = if one.is_struct { (23, "struct") } else { (5, "class") };
                let mut class = Self::new(name, kind, title(word));
                class.doc = one.doc.clone().unwrap_or_default();
                class.bases = one.bases.iter().map(|base| base.name.text.clone()).collect();

                for field in &one.fields {
                    class.members.push(Self::new(&field.name, 8, write_param(field)));
                }
                class.params = one.fields.iter().map(write_param).collect();
                class.add(file, &one.methods, &one.consts);
                class
            }

            Item::Enum(one) => Self::enumeration(file, one),
            Item::Trait(one) => {
                let mut contract = Self::new(name, 11, title("trait"));
                contract.doc = one.doc.clone().unwrap_or_default();
                contract.add(file, &one.needed, &[]);
                contract.add(file, &one.methods, &[]);
                contract
            }

            Item::Implement(one) => {
                let mut target = Self::new(name, 19, title("implement"));
                target.contract = one.contract.is_some();
                target.add(file, &one.methods, &[]);
                target
            }

            Item::Function(one) => Self::function(one, 12),
            Item::Const(one) => Self::constant(file, one),
            Item::Alias(one) => {
                let distinct = if one.distinct { "distinct " } else { "" };
                Self::new(
                    name,
                    26,
                    format!("type {} = {distinct}{}", name.text, write_type(&one.ty)),
                )
            }
        };

        symbol.members.sort_by_key(|one| one.name.span.start);
        symbol
    }

    /// An enum, including the fields of each variant.
    fn enumeration(file: &SourceFile, one: &crate::syntax::tree::Enum) -> Self {
        let mut symbol = Self::new(&one.name, 10, format!("enum {}", one.name.text));
        symbol.doc = one.doc.clone().unwrap_or_default();
        for variant in &one.variants {
            let parts: Vec<_> = variant.parts.iter().map(write_param).collect();
            let mut detail = format!("{}.{}", one.name.text, variant.name.text);
            if !parts.is_empty() {
                detail.push_str(&format!("({})", parts.join(", ")));
            }

            let mut item = Self::new(&variant.name, 22, detail);
            item.params = parts;
            symbol.members.push(item);
        }
        symbol.add(file, &one.methods, &one.consts);
        symbol
    }

    /// A constant with its declared type and initializer.
    fn constant(file: &SourceFile, one: &Const) -> Self {
        let span = one.name.span.to(one.value.span);
        let detail = file.text[span.start..span.end].to_owned();
        Self::new(&one.name, 14, detail)
    }

    /// Add the methods and constants of a type.
    fn add(&mut self, file: &SourceFile, methods: &[Function], constants: &[Const]) {
        self.members.extend(methods.iter().map(|one| Self::function(one, 6)));
        self.members.extend(constants.iter().map(|one| Self::constant(file, one)));
    }

    /// A hierarchical LSP document symbol.
    fn outline(&self, file: &SourceFile) -> Json {
        let children = self.members.iter().map(|one| one.outline(file)).collect();
        object([
            ("name", text(&self.name.text)),
            ("kind", Json::Number(self.kind.into())),
            ("detail", text(&self.detail)),
            ("range", range(file, self.extent)),
            ("selectionRange", range(file, self.name.span)),
            ("children", Json::List(children)),
        ])
    }
}

/// The top-level items with their full spans.
pub fn symbols(file: &SourceFile, module: &Module) -> Vec<Symbol> {
    let mut found = Vec::new();
    let mut end = file.text.len();
    for item in module.items.iter().rev() {
        let mut symbol = Symbol::item(file, item);
        let start = symbol.name.span.start;
        let line = file.text[..start].rfind('\n').map_or(0, |i| i + 1);
        symbol.extent = Span::new(line, file.text[..end].trim_end().len());
        end = line;
        found.push(symbol);
    }
    found.reverse();
    found
}

/// The document outline in declaration order.
pub fn outline(file: &SourceFile, items: &[Symbol]) -> Json {
    Json::List(items.iter().map(|one| one.outline(file)).collect())
}
