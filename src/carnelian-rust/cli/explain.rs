//! `carnelian explain`: what a program copies, where, and why.

use std::io;

use crate::cargo::{Crates, Shared};
use crate::cli::files::{read, say};
use crate::cli::run::{Streams, DONE, FAILED, WRONG};
use crate::diagnostics::{render, Diagnostic, Kind};
use crate::lower::forms::{Copy, Why};
use crate::source::SourceFile;

/// The longest value that a message repeats.
const LONGEST: usize = 40;

/// Tells of every copy in the files, and how many there are.
pub fn explain(files: &[&str], to: &mut Streams) -> io::Result<i32> {
    let (mut worst, mut all, mut repeated, mut asked) = (DONE, 0, 0, 0);

    for path in files {
        let Some(file) = read(path, to)? else {
            worst = FAILED;
            continue;
        };

        let module = match Shared::default().forms(&file, &mut Crates::near(&file.name), false) {
            Ok(module) => module,
            Err(found) => {
                say(&found, &file, to)?;
                worst = worst.max(WRONG);
                continue;
            }
        };

        for one in &module.copies {
            writeln!(to.out, "{}", render(&told(one, &file), &file))?;
        }
        all += module.copies.len();
        repeated += module.copies.iter().filter(|one| one.is_repeated).count();
        asked += module.clones;
    }

    writeln!(to.out, "{}", summary(all, repeated, asked))?;
    Ok(worst)
}

/// A line with the numbers.
fn summary(all: usize, repeated: usize, asked: usize) -> String {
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
    text
}

/// A copy, as the message for a user.
fn told(one: &Copy, file: &SourceFile) -> Diagnostic {
    let what = short(&file.text[one.span.start..one.span.end]);
    let often = if one.is_repeated { ", each time the loop comes here" } else { "" };
    let message = format!("`{what}` is copied{often}");

    let line_of = |at: usize| file.place(at).line;
    let why = match &one.why {
        Why::PartOf(of) => format!("it is in `{}`, which keeps it", short(of)),
        Why::ItemOf(Some(of)) => format!("it is an item of `{}`, which keeps it", short(of)),
        Why::ItemOf(None) => "it is an item of what the loop goes through".to_owned(),
        Why::Lent(..) => "it belongs to whoever calls this".to_owned(),

        Why::NeededAt(name, at) => match line_of(at.start) {
            line if line == line_of(one.span.start) => format!("this line needs `{name}` again"),
            line => format!("line {line} needs `{name}` again"),
        },
        Why::NeededAgain(name) => format!("the next turn of the loop needs `{name}` again"),
        Why::Changes => "what it is taken from changes while it is in use".to_owned(),
        Why::Together => "both places have the same items afterwards".to_owned(),
        Why::NewKey => "a new entry keeps a key of its own; one that is there has it".to_owned(),
        Why::Constant => "it is there for the whole program".to_owned(),
        Why::Kept => "something else keeps it".to_owned(),
    };

    let told = Diagnostic::new(Kind::Copy, one.span, message).or("why", why);
    match &one.why {
        Why::Lent(name, Some(ty)) => told.or("to get it instead", format!("take {name}: {ty}")),
        _ => told,
    }
}

/// The beginning of a value, when it is long.
fn short(text: &str) -> String {
    let line = text.lines().next().unwrap_or("");
    match line.chars().count() > LONGEST || line.len() < text.len() {
        true => line.chars().take(LONGEST).collect::<String>() + "...",
        false => line.to_owned(),
    }
}
