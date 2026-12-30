//! What programs do, step by step: each `tests/corpus/steps/NAME.crn` against `NAME.txt`.
//!
//! `CARNELIAN_BLESS=1` writes the texts anew. Read what changed.

use std::fs;
use std::path::{Path, PathBuf};

use carnelian::diagnostics::render;
use carnelian::source::SourceFile;
use carnelian::{lent, steps_text, Crates};

/// The programs, by their names.
fn programs() -> Vec<PathBuf> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus/steps");
    let all = fs::read_dir(folder).unwrap().map(|one| one.unwrap().path());

    let mut all: Vec<PathBuf> =
        all.filter(|path| path.extension().is_some_and(|end| end == "crn")).collect();
    all.sort();
    all
}

/// Each program does what its text says, in that order.
#[test]
fn steps() {
    std::env::set_var("CARNELIAN_STEPS", "1");
    let is_new = std::env::var_os("CARNELIAN_BLESS").is_some();
    let mut wrong = Vec::new();

    let programs = programs();
    assert!(!programs.is_empty(), "there is no program to look at");
    for path in programs {
        let text = fs::read_to_string(&path).unwrap().replace("\r\n", "\n");
        let name = path.file_name().unwrap().to_str().unwrap();
        let file = SourceFile::new(name, &text);

        let made = steps_text(&file, &mut Crates::near(&file.name)).unwrap_or_else(|found| {
            let found: Vec<String> = found.iter().map(|one| render(one, &file)).collect();
            panic!("{}", found.join("\n"))
        });
        assert!(!made.contains("missing "), "{name} has a part without steps:\n{made}");

        let expected = path.with_extension("txt");
        if is_new {
            fs::write(&expected, &made).unwrap();
        }

        let before = fs::read_to_string(&expected).unwrap_or_default().replace("\r\n", "\n");
        if before != made {
            wrong.push(format!("{name}\n{made}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
}

/// Every line that says `# wrong` is refused, and no other one is.
#[test]
fn refused() {
    std::env::set_var("CARNELIAN_STEPS", "1");
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus/steps/refused");
    let mut count = 0;

    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let text = fs::read_to_string(&path).unwrap().replace("\r\n", "\n");
        let file = SourceFile::new(path.file_name().unwrap().to_str().unwrap(), &text);
        let marked = |(at, line): (usize, &str)| line.ends_with("# wrong").then_some(at + 1);
        let wanted: Vec<usize> = text.lines().enumerate().filter_map(marked).collect();

        let found = steps_text(&file, &mut Crates::near(&file.name)).err().unwrap_or_default();
        let mut lines: Vec<usize> =
            found.iter().map(|one| file.place(one.span.start).line).collect();
        lines.dedup();

        let said: Vec<String> = found.iter().map(|one| render(one, &file)).collect();
        assert_eq!(lines, wanted, "{}", said.join("\n"));
        count += wanted.len();
    }
    assert!(count > 0, "there is nothing that is refused");
}

/// Behind each function stand the parameters that stay with the caller, as in `# lends xs, other`.
#[test]
fn lent_parameters() {
    std::env::set_var("CARNELIAN_STEPS", "1");
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus/steps/lent");
    let mut count = 0;

    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let text = fs::read_to_string(&path).unwrap().replace("\r\n", "\n");
        let file = SourceFile::new(path.to_str().unwrap(), &text);
        let found = lent(&file, &mut Crates::near(&file.name));
        let found = found.unwrap_or_else(|wrong| {
            panic!("{}", wrong.iter().map(|one| render(one, &file)).collect::<String>())
        });

        for line in text.lines() {
            let Some((head, wanted)) = line.split_once("# lends") else { continue };
            let name = head.trim_start().trim_start_matches("def ").split('(').next().unwrap();
            let ends = |one: &&String| one.rsplit('.').next() == Some(name);
            let key = found.keys().find(ends).unwrap();
            assert_eq!(found[key].join(", "), wanted.trim(), "{key}");
            count += 1;
        }
    }
    assert!(count > 25, "only {count} functions were looked at");
}
