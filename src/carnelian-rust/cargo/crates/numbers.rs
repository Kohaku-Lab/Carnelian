//! The numeric settings of the nearest Cargo project, with diagnostics on the manifest.

use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::ops::Range;
use std::path::Path;
use std::sync::Arc;

use toml::de::DeTable;

use crate::cargo::crates::Crates;
use crate::diagnostics::{Diagnostic, Kind};
use crate::source::{SourceFile, Span};
use crate::types::Numbers;

/// The manifest's identity and its choices, shared by all local files.
#[derive(Default)]
pub(super) struct Settings {
    choices: Numbers,
    stamp: u64,
}

impl Crates {
    /// The numeric choices that apply throughout this compilation.
    pub fn with_numbers(mut self, options: Numbers) -> Self {
        self.options = options;
        self
    }

    /// Numeric defaults for user code. Library declarations always use their own widths.
    pub(crate) fn numbers(&self) -> Result<Numbers, Diagnostic> {
        if self.files.standard().is_some() {
            return Ok(Numbers::default());
        }
        self.settings().map(|s| s.choices.with(self.options))
    }

    /// The cache key also changes when only the manifest changes.
    pub(crate) fn numeric_key(&self) -> (u64, Numbers) {
        self.settings().map(|s| (s.stamp, s.choices.with(self.options))).unwrap_or_default()
    }

    /// The active, nonstandard widths for generated code.
    pub(crate) fn description(&self) -> Option<String> {
        self.numbers().ok()?.description()
    }

    /// The origin of non-default numbers in the current compilation.
    pub(crate) fn numeric_source(&self) -> String {
        match (&self.project, self.options == Numbers::default()) {
            (Some(folder), true) => folder.join("Cargo.toml").display().to_string(),
            (Some(folder), false) => {
                format!("{} and command line", folder.join("Cargo.toml").display())
            }
            _ => "command line".to_owned(),
        }
    }

    /// Reads at most one manifest, even when a project imports many files.
    fn settings(&self) -> Result<&Settings, Diagnostic> {
        let read = || match &self.project {
            Some(folder) => read_settings(&folder.join("Cargo.toml")),
            None => Ok(Settings::default()),
        };
        self.settings.get_or_init(read).as_ref().map_err(Clone::clone)
    }
}

/// The choices and the bytes on which a compiled artifact depends.
fn read_settings(path: &Path) -> Result<Settings, Diagnostic> {
    let name = path.to_string_lossy();
    let text = fs::read_to_string(path).map_err(|why| {
        mistake(&SourceFile::new(name.as_ref(), ""), 0..0, format!("cannot read {name}: {why}"))
    })?;
    let source = SourceFile::new(name.as_ref(), &text);
    let choices = parse(&source)?;
    let mut stamp = DefaultHasher::new();
    (path, text).hash(&mut stamp);
    Ok(Settings { choices, stamp: stamp.finish() })
}

/// Only `[package.metadata.carnelian]` is a source of numeric defaults.
fn parse(file: &SourceFile) -> Result<Numbers, Diagnostic> {
    let doc = DeTable::parse(&file.text)
        .map_err(|why| mistake(file, why.span().unwrap_or_default(), why.message().to_owned()))?;
    let mut table = doc.get_ref();
    for path in ["package", "metadata", "carnelian"] {
        let entry = table.iter().find(|(k, _)| k.get_ref().as_ref() == path);
        let Some((_, part)) = entry else { return Ok(Numbers::default()) };
        table = part
            .get_ref()
            .as_table()
            .ok_or_else(|| mistake(file, part.span(), format!("`{path}` must be a table")))?;
    }

    let mut settings = Numbers::default();
    for (key, value) in table {
        let name = key.get_ref().as_ref();
        let text = value.get_ref().as_str();

        if let Err(why) = settings.set(name, text.unwrap_or_default()) {
            let unknown = !matches!(name, "int" | "float");
            let span = if unknown { key.span() } else { value.span() };
            let why =
                if !unknown && text.is_none() { format!("`{name}` must be a string") } else { why };
            return Err(mistake(file, span, why));
        }
    }
    Ok(settings)
}

/// The original file, rather than the file whose compilation asked for it.
fn mistake(file: &SourceFile, at: Range<usize>, why: String) -> Diagnostic {
    let mut error = Diagnostic::new(Kind::Error, Span::new(at.start, at.end), why);
    error.origin = Some(Arc::new(file.clone()));
    error
}
