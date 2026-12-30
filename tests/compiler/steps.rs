//! What programs do, step by step: each `tests/corpus/steps/NAME.crn` against `NAME.txt`.
//!
//! `CARNELIAN_BLESS=1` writes the texts anew. Read what changed.

use std::fs;
use std::path::{Path, PathBuf};

use carnelian::diagnostics::render;
use carnelian::source::SourceFile;
use carnelian::{steps_text, Crates};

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
