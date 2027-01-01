//! `carnelian explain`: what a program copies, where, and why.

use std::collections::BTreeSet;
use std::io;
use std::path::Path;

use crate::cargo::{Checked, Crates, Shared};
use crate::cli::files::{read, say};
use crate::cli::nearby::note_nearby;
use crate::cli::run::{Streams, DONE, FAILED, WRONG};
use crate::diagnostics::{render, Diagnostic, Kind};
use crate::form::rust::{Copy, Module, Scan, Why};
use crate::program::{Exit, ExprKind, Rescue, Stmt, StmtKind};
use crate::source::SourceFile;
use crate::types::builtins::ROOT_ERROR;
use crate::types::said;

/// The longest value that a message repeats.
const LONGEST: usize = 40;

/// A file as `build` turns it into Rust, among the files around it.
fn lowered(
    file: &SourceFile,
    mut crates: Crates,
) -> Result<(Module, Vec<String>), Vec<Diagnostic>> {
    let mut shared = Shared::default();
    let mut one = Checked::read(Path::new(&file.name), file, &mut crates)?;
    let wrong = note_nearby(&mut one, &mut crates, &mut shared);
    if !wrong.is_empty() {
        return Err(wrong);
    }

    let module = shared.lower_module(&mut one.program, file, false)?;
    let mut errors = Vec::new();
    for (f, owner) in one.program.all_functions().filter(|(f, _)| f.raises == [ROOT_ERROR]) {
        let mut types = BTreeSet::new();
        outgoing(&f.body, &mut types);
        if !types.is_empty() {
            let name = owner.map_or_else(|| f.name.clone(), |class| format!("{class}.{}", f.name));
            let names: Vec<_> = types.iter().map(|name| said(name)).collect();
            errors.push(format!("{}: {name} may raise {}", file.name, names.join(", ")));
        }
    }

    Ok((module, errors))
}

/// Errors that leave this function, not ones handled inside it.
fn outgoing(lines: &[Stmt], types: &mut BTreeSet<String>) {
    for line in lines {
        match &line.kind {
            StmtKind::Raise { error, exit: Exit::Caller, .. } => {
                types.insert(error.name.clone());
            }
            StmtKind::Again { errors, exit: Exit::Caller } => {
                types.extend(errors.iter().cloned());
            }
            _ => {}
        }

        for value in line.values() {
            value.walk(&mut |part| {
                if let ExprKind::Handled { raises, how, exit: Exit::Caller, .. } = &part.kind {
                    match how {
                        Rescue::Pass => types.extend(raises.iter().cloned()),
                        Rescue::Other(e) => types.extend([e.name.clone()]),
                        Rescue::Stop => {}
                    }
                }
            });
        }

        for block in line.blocks() {
            outgoing(block, types);
        }
    }
}

/// The argument transport chosen for each worker, without guessing from Rust text.
fn workers(module: &Module, file: &SourceFile, to: &mut Streams) -> io::Result<()> {
    for (span, message) in &module.jobs {
        let (origin, at) = module.resolve_span(*span, file);
        let line = origin.place(at.start).line;
        writeln!(to.out, "{}:{line}: {message}", origin.name)?;
    }
    Ok(())
}

/// Tells of every copy and linear text scan in the files, and how many there are.
pub fn explain(files: &[&str], to: &mut Streams) -> io::Result<i32> {
    let (mut worst, mut all, mut repeated, mut asked, mut scans) = (DONE, 0, 0, 0, 0);

    for path in files {
        let Some(file) = read(path, to)? else {
            worst = FAILED;
            continue;
        };

        let (module, errors) = match lowered(&file, to.project(&file.name)?) {
            Ok(module) => module,
            Err(found) => {
                say(&found, &file, to)?;
                worst = worst.max(WRONG);
                continue;
            }
        };

        for error in errors {
            writeln!(to.out, "{error}")?;
        }
        workers(&module, &file, to)?;

        let mut notes: Vec<(usize, &SourceFile, Diagnostic)> = module
            .copies
            .iter()
            .map(|one| {
                let (origin, note) = told(one, &module, &file);
                (one.span.start, origin, note)
            })
            .collect();
        notes.extend(module.scans.iter().map(|one| {
            let (origin, note) = scanned(one, &module, &file);
            (one.span.start, origin, note)
        }));

        notes.sort_by_key(|(start, _, _)| *start);
        for (_, origin, note) in notes {
            writeln!(to.out, "{}", render(&note, origin))?;
        }

        all += module.copies.len();
        repeated += module.copies.iter().filter(|one| one.is_repeated).count();
        asked += module.clones;
        scans += module.scans.len();
    }

    writeln!(to.out, "{}", summary(all, repeated, asked, scans))?;
    Ok(worst)
}

/// A line with the numbers.
fn summary(all: usize, repeated: usize, asked: usize, scans: usize) -> String {
    let mut text = match all {
        0 => "nothing is copied".to_owned(),
        1 => "1 value is copied".to_owned(),
        _ => format!("{all} values are copied"),
    };
    if repeated > 0 {
        text += &format!(", {repeated} of them in a loop");
    }

    if asked > 0 {
        text += &format!("; the program asks for {asked} more with `clone`");
    }
    if scans == 1 {
        text += "; 1 text index counts from the start";
    } else if scans > 1 {
        text += &format!("; {scans} text indices count from the start");
    }
    text
}

/// A text index that walks characters from the start, as a message for a user.
fn scanned<'a>(
    one: &Scan,
    module: &'a Module,
    file: &'a SourceFile,
) -> (&'a SourceFile, Diagnostic) {
    let (origin, span) = module.resolve_span(one.span, file);
    let what = short(&origin.text[span.start..span.end]);
    let often = if one.is_repeated { ", each time the loop comes here" } else { "" };
    let message = format!("`{what}` counts characters from the start{often}");
    let note = Diagnostic::new(Kind::Scan, span, message)
        .or("why", "UTF-8 characters have different widths, so indexing walks from byte 0")
        .or("to avoid it", "for ch in text: or text.chars()");
    (origin, note)
}

/// A copy, as the message for a user.
fn told<'a>(one: &Copy, module: &'a Module, file: &'a SourceFile) -> (&'a SourceFile, Diagnostic) {
    let (origin, span) = module.resolve_span(one.span, file);
    let what = short(&origin.text[span.start..span.end]);
    let often = if one.is_repeated { ", each time the loop comes here" } else { "" };
    let message = format!("`{what}` is copied{often}");

    let why = match &one.why {
        Why::PartOf(of) => format!("it is in `{}`, which keeps it", short(of)),
        Why::ItemOf(Some(of)) => format!("it is an item of `{}`, which keeps it", short(of)),
        Why::ItemOf(None) => "it is an item of what the loop goes through".to_owned(),
        Why::Lent(..) => "it belongs to whoever calls this".to_owned(),

        Why::NeededAt(name, at) => {
            let (at_file, at_orig) = module.resolve_span(*at, file);
            let line = at_file.place(at_orig.start).line;
            if at_file.name != origin.name {
                format!("{}:{line} needs `{name}` again", at_file.name)
            } else if line == origin.place(span.start).line {
                format!("this line needs `{name}` again")
            } else {
                format!("line {line} needs `{name}` again")
            }
        }

        Why::NeededAgain(name) => format!("the next turn of the loop needs `{name}` again"),
        Why::Together => "both places have the same items afterwards".to_owned(),
        Why::Constant => "it is there for the whole program".to_owned(),
        Why::Slice(Some(of)) => format!("it is a slice of `{}`, which keeps it", short(of)),
        Why::Slice(None) => "only a slice is kept, not the whole value".to_owned(),
        Why::Kept => "something else keeps it".to_owned(),
        Why::PythonArray { owned: true } => {
            "`own` requires storage independent of the Python array".into()
        }
        Why::PythonArray { owned: false } => "the list may outlive the Python array loan".into(),
    };

    let told = Diagnostic::new(Kind::Copy, span, message).or("why", why);
    let note = match &one.why {
        Why::Lent(name, Some(ty)) => told.or("to get it instead", format!("{name}: own {ty}")),
        _ => told,
    };
    (origin, note)
}

/// The beginning of a value, when it is long.
fn short(text: &str) -> String {
    let line = text.lines().next().unwrap_or("");
    match line.chars().count() > LONGEST || line.len() < text.len() {
        true => line.chars().take(LONGEST).collect::<String>() + "...",
        false => line.to_owned(),
    }
}
