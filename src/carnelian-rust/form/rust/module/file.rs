//! A whole file of Rust.

use std::collections::{BTreeMap, BTreeSet};

use crate::diagnostics::Diagnostic;
use crate::form::rust::{
    Added, Binding, Const, Contract, Copy, Detached, Enum, ErrorSet, Function, Helper, Scan, Struct,
};
use crate::program::{CopiedSpan, Needs};
use crate::source::{SourceFile, Span};

/// A standard module, or the Rust path to the file that already defines it.
#[derive(Clone, Debug)]
pub enum Standard {
    Defined(Box<(Module, SourceFile)>),
    Shared(String),
}

/// What the pointers are that several names share.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pointers {
    /// `crn::Shared`, for one thread.
    #[default]
    Plain,
    /// `crn::Shared`, for all threads of Python when the crate is built for it.
    Python,
}

impl Pointers {
    /// Those of a project that has these needs.
    pub fn of(needs: &Needs) -> Self {
        if needs.goes_to_python {
            Self::Python
        } else {
            Self::Plain
        }
    }
}

impl Module {
    /// A parse error moved into another module of the same project.
    pub fn parse_error(ty: &str, value: &str, history: bool) -> String {
        let prior = if history { format!(", __prior: {value}.__prior") } else { String::new() };
        format!("{ty} {{ message: {value}.message{prior} }}")
    }

    /// A complete module, or the translations missing from this file and its standard library.
    pub fn complete(mut self) -> Result<Self, Vec<Diagnostic>> {
        self.collect_missing();
        if self.missing.is_empty() {
            Ok(self)
        } else {
            Err(self.missing)
        }
    }

    /// Detached copies come from this source; library files have their own line numbers.
    fn collect_missing(&mut self) {
        if let Some(detached) = &mut self.detached {
            for error in std::mem::take(&mut detached.module.missing) {
                if !self.missing.contains(&error) {
                    self.missing.push(error);
                }
            }
        }

        for entry in self.library.values_mut() {
            let Standard::Defined(pair) = entry else { continue };
            let (module, file) = &mut **pair;
            module.collect_missing();
            if !module.missing.is_empty() {
                let source = std::sync::Arc::new(file.clone());
                for mut error in module.missing.drain(..) {
                    error.origin.get_or_insert_with(|| source.clone());
                    self.missing.push(error);
                }
            }
        }
    }
}

/// A Rust file.
#[derive(Clone, Debug, Default)]
pub struct Module {
    /// Parts of this file that the compiler could not translate.
    pub missing: Vec<Diagnostic>,
    pub pointers: Pointers,
    /// The file that owns this project's IO context wrapper.
    pub context_owner: Option<String>,
    /// How many modules lie between this one and that of the file, whose paths it has.
    pub depth: usize,
    /// Whether nobody keeps the `.crn` file, so that no message may name it.
    pub stands_alone: bool,
    pub library: BTreeMap<String, Standard>,
    /// The text that says what it is for.
    pub doc: Option<String>,
    /// Helpers whose types the file shows to others.
    pub shows: Vec<&'static str>,
    /// The traits of other files whose methods it calls.
    pub uses: Vec<String>,
    /// Distinct scalar names and the Rust types inside them.
    pub distinct: Vec<(String, String, bool)>,
    /// Short names for signatures shared by several declarations.
    pub callbacks: Vec<(String, String)>,
    pub shown_distinct: BTreeSet<String>,
    pub consts: Vec<Const>,
    pub contracts: Vec<Contract>,
    pub added: Vec<Added>,
    /// Every class with its immediate parent, by Rust path.
    pub parents: Option<BTreeMap<String, String>>,
    pub needs: Needs,
    pub structs: Vec<Struct>,
    pub enums: Vec<Enum>,
    /// Types of other files that this one writes as text.
    pub shown_structs: Vec<Struct>,
    pub shown_enums: Vec<Enum>,
    pub error_sets: Vec<ErrorSet>,
    pub functions: Vec<Function>,
    /// The types of other files that turn into the `ParseError` of this one.
    pub parses: Vec<String>,
    /// The helpers the functions call.
    pub helpers: BTreeSet<Helper>,
    /// Those that the part for Python calls.
    pub asked: BTreeSet<Helper>,
    /// What runs without the GIL when Python calls it.
    pub detached: Option<Box<Detached>>,
    /// What Python may use, if it may use something.
    pub python: Option<Binding>,
    /// What its lines copy, in their order, and how often they ask for a copy with `clone`.
    pub copies: Vec<Copy>,
    /// Text indices that walk UTF-8 characters from the start.
    pub scans: Vec<Scan>,
    /// Decisions about the data crossing a thread boundary.
    pub jobs: Vec<(Span, String)>,
    pub clones: usize,
    /// Shifted span ranges for code copied from ancestor classes in other files.
    pub copied: Vec<CopiedSpan>,
}

impl Module {
    /// Resolves a span to its original source file and span, accounting for copied ancestor methods.
    pub fn resolve_span<'a>(&'a self, span: Span, file: &'a SourceFile) -> (&'a SourceFile, Span) {
        self.copied.iter().find_map(|entry| entry.resolve(span)).unwrap_or((file, span))
    }

    /// Maps a shifted span back to its own-file span (or the subclass span for foreign copies).
    pub fn own_span(&self, span: Span, own_name: &str) -> Span {
        let Some(entry) = self.copied.iter().find(|entry| entry.resolve(span).is_some()) else {
            return span;
        };
        match entry.resolve(span) {
            Some((source, orig)) if source.name == own_name => orig,
            _ => entry.class_span(),
        }
    }

    /// Whether this module holds any code originating from a file other than `own_name`.
    pub fn has_foreign_copied(&self, own_name: &str) -> bool {
        self.copied.iter().any(|entry| entry.has_foreign(own_name))
    }
}
