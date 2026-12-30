//! A whole file of Rust.

use std::collections::{BTreeMap, BTreeSet};

use crate::form::rust::{
    Added, Binding, Const, Contract, Copy, Detached, Enum, ErrorSet, Function, Helper, Kinds, Scan,
    Struct,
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

/// A Rust file.
#[derive(Clone, Debug, Default)]
pub struct Module {
    pub pointers: Pointers,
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
    pub kinds: Vec<Kinds>,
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
