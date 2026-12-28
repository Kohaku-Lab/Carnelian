//! Tests of reading and writing programs.

mod forms;
mod mistakes;

use crate::source::SourceFile;
use crate::syntax::{parse, write};

/// Lines as a text.
fn lines(all: &[&str]) -> String {
    all.iter().map(|one| format!("{one}\n")).collect()
}

/// The line and the message of each mistake, and the names of the functions that were read.
fn mistakes(text: &str) -> (Vec<(usize, String)>, Vec<String>) {
    let file = SourceFile::new("a.crn", text);
    let (module, found) = parse(&file);

    let said =
        found.into_iter().map(|one| (file.place(one.span.start).line, one.message)).collect();
    let read = module.items.iter().map(|one| one.name().text.clone()).collect();
    (said, read)
}

/// The text of a file that has no mistake, read and written again.
fn again(text: &str) -> String {
    let (module, found) = parse(&SourceFile::new("a.crn", text));
    assert!(found.is_empty(), "{found:?}");
    write(&module)
}

/// A value, read and written again.
fn value_again(text: &str) -> String {
    let written = again(&format!("def f():\n    return {text}\n"));
    written.trim().rsplit("return ").next().unwrap().to_owned()
}
