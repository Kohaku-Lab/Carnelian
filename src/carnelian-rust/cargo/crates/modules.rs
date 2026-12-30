//! Rust modules declared beside generated Carnelian modules.

use std::fs;
use std::path::Path;

use crate::cargo::crates::Crates;
use crate::cargo::files::module_name;
use crate::diagnostics::{Diagnostic, Kind};
use crate::source::Span;

impl Crates {
    /// The Rust file declared under the name of this Carnelian module, if any.
    pub(crate) fn module_conflict(&self, file: &str) -> Option<Diagnostic> {
        let project = self.project.as_ref().filter(|_| self.is_strict)?;
        let path = project.join(file);
        let folder = path.parent()?;
        let name = module_name(&path).ok()?;
        let stem = name.trim_start_matches("r#");
        let other = [folder.join(format!("{stem}.rs")), folder.join(stem).join("mod.rs")];
        let other = other.iter().find(|p| p.is_file())?;

        let parents = [
            folder.join("main.rs"),
            folder.join("lib.rs"),
            folder.join("mod.rs"),
            folder.with_extension("rs"),
        ];

        let declared = parents.iter().filter(|parent| *parent != other).any(|parent| {
            let Ok(text) = fs::read_to_string(parent) else { return false };
            text.contains("carnelian.rs") && declares(&text, &name)
        });
        if !declared {
            return None;
        }

        let shown = |p: &Path| {
            p.strip_prefix(project).unwrap_or(p).display().to_string().replace('\\', "/")
        };
        let message =
            format!("`{}` and `{}` both define module `{name}`", shown(&path), shown(other));
        Some(
            Diagnostic::new(Kind::Name, Span::new(0, 0), message)
                .or("rename one file", format!("{stem}_items.crn")),
        )
    }
}

/// A plain top-level `mod name;`, with or without visibility.
fn declares(mut text: &str, name: &str) -> bool {
    let mut depth = 0;
    let mut words = Vec::new();

    while let Some((word, rest)) = token(text.trim_start()) {
        text = rest;
        match word {
            "{" => depth += 1,
            "}" => {
                depth -= 1;
                words.clear();
            }
            "" => {}
            _ if depth != 0 => {}

            ";" => {
                let plain = matches!(
                    words.as_slice(),
                    ["mod", _] | ["pub", "mod", _] | ["pub", "(", "crate", ")", "mod", _]
                );
                if plain && words.last() == Some(&name) {
                    return true;
                }
                words.clear();
            }

            _ => words.push(word),
        }
    }
    false
}

/// The next word or punctuation mark, with comments and strings left out.
fn token(text: &str) -> Option<(&str, &str)> {
    if let Some(rest) = text.strip_prefix("//") {
        return Some(("", rest.split_once('\n')?.1));
    }
    if let Some(rest) = text.strip_prefix("/*") {
        return Some(("", after_comment(rest)));
    }
    if let Some(rest) = text.strip_prefix('"') {
        return Some(("", after_string(rest)));
    }

    let word = |c: char| c.is_alphanumeric() || matches!(c, '_' | '#');
    let end = text.find(|c| !word(c)).unwrap_or(text.len());
    let (one, rest) = text.split_at(end.max(text.chars().next()?.len_utf8()));
    if let Some(hashes) = one.strip_prefix('r').or_else(|| one.strip_prefix("br")) {
        if hashes.chars().all(|c| c == '#') && rest.starts_with('"') {
            return Some(("", rest[1..].split_once(&format!("\"{hashes}"))?.1));
        }
    }
    Some((one, rest))
}

/// What follows a block comment, including its nested comments.
fn after_comment(mut text: &str) -> &str {
    let mut depth = 1;
    while let Some(at) = text.find(['/', '*']) {
        text = &text[at..];
        if let Some(rest) = text.strip_prefix("/*") {
            depth += 1;
            text = rest;
        } else if let Some(rest) = text.strip_prefix("*/") {
            depth -= 1;

            if depth == 0 {
                return rest;
            }
            text = rest;
        } else {
            text = &text[1..];
        }
    }
    ""
}

/// What follows a quoted string.
fn after_string(text: &str) -> &str {
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                chars.next();
            }
            '"' => return chars.as_str(),
            _ => {}
        }
    }
    ""
}
