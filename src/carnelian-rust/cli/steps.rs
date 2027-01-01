//! `carnelian steps`: the bodies of the functions of one file, in source order.

use std::collections::BTreeMap;
use std::io;

use crate::cargo::{Crates, Shared};
use crate::check::distance;
use crate::cli::files::{checked, read, say};
use crate::cli::run::{Streams, DONE, FAILED, WRONG};
use crate::diagnostics::{missing, Diagnostic};
use crate::homes::name_of;
use crate::program::{CopiedSpan, Program};
use crate::source::{SourceFile, Span};
use crate::steps::{self, Body, Line, Make, Step};
use crate::syntax::parse;
use crate::syntax::tree::{Function, Item, Stmt, StmtKind};

/// Checks the entire file before showing any of its functions.
pub fn steps(path: &str, wanted: Option<&str>, to: &mut Streams) -> io::Result<i32> {
    let Some(file) = read(path, to)? else { return Ok(FAILED) };
    let mut crates = Crates::near(&file.name);
    let mut shared = Shared::default();
    let Some(program) = checked(&file, &mut crates, &mut shared, to)? else {
        return Ok(WRONG);
    };
    if let Some(why) = crates.source_project().and_then(|root| shared.library.missing(root)) {
        writeln!(to.err, "carnelian: {why}")?;
        return Ok(WRONG);
    }

    let mut listing = Listing {
        file: &file,
        wanted,
        names: names(&file),
        copied: &program.copied,
        bodies: BTreeMap::new(),
    };
    if let Err(found) = listing.functions(&program) {
        say(&found, &file, to)?;
        return Ok(WRONG);
    }

    listing.show(to)
}

/// Each definition by its source position, with text only for the requested names.
struct Listing<'a> {
    file: &'a SourceFile,
    wanted: Option<&'a str>,
    names: BTreeMap<usize, String>,
    copied: &'a [CopiedSpan],
    bodies: BTreeMap<usize, (String, String)>,
}

impl Listing<'_> {
    /// A position in this file, even in a constructor merged with a parent's code.
    fn here(&self, span: Span) -> Option<usize> {
        let original = self.copied.iter().find_map(|entry| entry.resolve(span));
        let (source, span) = original.unwrap_or((self.file, span));
        (source.name == self.file.name).then_some(span.start)
    }

    /// A single name must select exactly one definition.
    fn show(&self, to: &mut Streams) -> io::Result<i32> {
        let selected = self.bodies.iter().filter(|(_, (_, text))| !text.is_empty());
        if let Some(name) = self.wanted {
            let lines = selected.clone().map(|(at, _)| self.file.place(*at).line.to_string());
            let lines: Vec<_> = lines.collect();

            if lines.is_empty() {
                write!(to.err, "carnelian: {} has no function `{name}`", self.file.name)?;
                let names = self.bodies.values().map(|(name, _)| name);
                if let Some(near) = names.min_by_key(|other| distance(name, other)) {
                    write!(to.err, "; did you mean `{near}`?")?;
                }
                writeln!(to.err)?;
                return Ok(FAILED);
            }

            if lines.len() > 1 {
                let places = lines.join(", ");
                writeln!(to.err, "carnelian: `{name}` is ambiguous: lines {places}")?;
                return Ok(FAILED);
            }
        }

        for (i, (_, (_, text))) in selected.enumerate() {
            if i > 0 {
                writeln!(to.out)?;
            }
            write!(to.out, "{text}")?;
        }
        Ok(DONE)
    }

    /// Only definitions written here, not generated copies or imported methods.
    fn functions(&mut self, program: &Program) -> Result<(), Vec<Diagnostic>> {
        let target = self.wanted.filter(|w| self.names.values().any(|name| name == w));
        for (one, class) in program.all_functions() {
            let Some(site) = self.here(one.span) else { continue };
            let Some(name) = self.names.get(&site) else { continue };
            if one.above_of.is_some() || (!one.is_local && name_of(&one.name, class) != *name) {
                continue;
            }

            if target.is_some_and(|want| !want.starts_with(name)) {
                continue;
            }
            let body = steps::steps(one).map_err(|parts| {
                parts.into_iter().map(|part| missing(part.what, part.span)).collect::<Vec<_>>()
            })?;
            self.add(site, name.clone(), &body, &body.lines);
        }
        Ok(())
    }

    /// A closure and its enclosing function share the same slots.
    fn add(&mut self, site: usize, name: String, body: &Body, lines: &[Line]) {
        let mut text = String::new();
        if self.wanted.is_none_or(|wanted| wanted == name) {
            text = format!("{name}:\n");
            let at = |span| self.here(span).map(|site| self.file.place(site).line);
            let width = self.file.place(self.file.text.len()).line.to_string().len().max(3);
            text += &steps::numbered(body, lines, width, &at);
        }
        self.nested(body, lines, &name);
        self.bodies.insert(site, (name, text));
    }

    /// Local names stand at the definition. Anonymous functions get their line and column.
    fn nested(&mut self, body: &Body, lines: &[Line], outer: &str) {
        for line in lines {
            if let Step::Make { what: Make::Closure { body: inner, .. }, .. } = &line.step {
                let Some(site) = self.here(line.span) else { continue };
                let name = self.names.get(&site).cloned().unwrap_or_else(|| {
                    let at = self.file.place(site);
                    format!("{outer}.<lambda at {}:{}>", at.line, at.column)
                });

                // A recursive function's own body takes precedence over its forwarding closure.
                if !self.bodies.contains_key(&site) {
                    self.add(site, name, body, inner);
                }
            } else {
                for block in line.step.below() {
                    self.nested(body, block, outer);
                }
            }
        }
    }
}

/// Names before the checker copies inherited methods and lifts recursive functions.
fn names(file: &SourceFile) -> BTreeMap<usize, String> {
    let mut names = BTreeMap::new();
    for item in parse(file).0.items {
        let methods = match &item {
            Item::Function(one) => {
                definition(&mut names, one, None);
                continue;
            }

            Item::Class(one) => &one.methods,
            Item::Trait(one) => &one.methods,
            Item::Enum(one) => &one.methods,
            Item::Implement(one) => &one.methods,
            _ => continue,
        };

        for method in methods {
            definition(&mut names, method, Some(&item.name().text));
        }
    }
    names
}

/// A definition and all the definitions in its body.
fn definition(names: &mut BTreeMap<usize, String>, one: &Function, outer: Option<&str>) {
    let name = name_of(&one.name.text, outer);
    let mut open: Vec<&[Stmt]> = vec![&one.body];
    while let Some(lines) = open.pop() {
        for line in lines {
            if let StmtKind::Function(inner) = &line.kind {
                definition(names, inner, Some(&name));
            }
            open.extend(line.blocks());
        }
    }
    names.insert(one.name.span.start, name);
}
