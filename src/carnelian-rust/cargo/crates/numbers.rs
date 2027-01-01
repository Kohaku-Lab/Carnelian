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
use crate::syntax::tree::Module;
use crate::types::Numbers;
use crate::Read;

/// The manifest's identity and its choices, shared by all local files.
#[derive(Default)]
pub(super) struct Settings {
    choices: Numbers,
    stamp: u64,
    /// Invalid numeric settings in otherwise readable TOML do not prevent crate lookups.
    invalid: Option<Diagnostic>,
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
        let settings = self.settings()?;
        match &settings.invalid {
            Some(wrong) => Err(wrong.clone()),
            None => Ok(settings.choices.with(self.options)),
        }
    }

    /// An early diagnostic does not hide an independent problem in the project settings.
    pub(crate) fn with_manifest_error(&self, mut found: Vec<Diagnostic>) -> Vec<Diagnostic> {
        if let Err(wrong) = self.numbers() {
            found.insert(0, wrong);
        }
        found
    }

    /// Check once with the defaults and command-line overrides, including local imports.
    /// The project error still prevents compilation.
    pub(crate) fn recover(&self, file: &SourceFile, module: &Module, wrong: Diagnostic) -> Read {
        let mut fallback = Self::new(self.project.clone(), self.is_strict, self.files.root.clone());
        fallback.files.opened = self.files.opened.clone();
        fallback.blocked = self.settings().err().map(|why| why.message);
        fallback.own = fallback.blocked.clone().map(Err);
        fallback.requested = self.requested.clone();
        fallback.options = self.options;
        fallback.settings = Ok(Settings::default()).into();

        let mut read = crate::analyze_imports(file, module, &mut fallback, self.options);
        read.found.insert(0, wrong);
        read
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
    let doc = DeTable::parse(&source.text).map_err(|why| {
        mistake(&source, why.span().unwrap_or_default(), why.message().to_owned())
    })?;
    let choices = parse(&source, doc.get_ref());

    let mut stamp = DefaultHasher::new();
    (path, text).hash(&mut stamp);
    let mut settings = Settings { stamp: stamp.finish(), ..Settings::default() };
    match choices {
        Ok(numbers) => settings.choices = numbers,
        Err(wrong) => settings.invalid = Some(wrong),
    }
    Ok(settings)
}

/// Only `[package.metadata.carnelian]` is a source of numeric defaults.
fn parse(file: &SourceFile, mut table: &DeTable<'_>) -> Result<Numbers, Diagnostic> {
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
