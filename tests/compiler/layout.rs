//! `carnelian format` on every program of the repository: it says the same afterwards, and stays so.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{env, fs, thread};

use carnelian::compile;
use carnelian::source::SourceFile;
use carnelian::syntax::{format, NoLayout};

/// Every `.crn` file below a folder.
fn programs(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let is_ours = !["target", "node_modules"].iter().any(|name| path.ends_with(name));
        if path.is_dir() && is_ours {
            programs(&path, found);
        } else if path.extension().is_some_and(|end| end == "crn") {
            found.push(path);
        }
    }
}

/// The Rust of a program without its numbers, among which are those of its lines, and without line ends.
fn rust(file: &SourceFile) -> Option<String> {
    let made = compile(file).ok()?;
    Some(made.text.chars().filter(|one| !one.is_ascii_digit() && !one.is_whitespace()).collect())
}

/// A file of the corpus, with one kind of line end.
fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap().replace("\r\n", "\n")
}

#[test]
fn a_program_is_laid_out_as_expected() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus/layout");
    let mut cases = 0;

    for entry in fs::read_dir(root).unwrap() {
        let case = entry.unwrap().path();
        let made = format(&SourceFile::new("main.crn", &read(&case.join("main.crn")))).unwrap();
        let expected = case.join("expected.crn");
        if env::var_os("CARNELIAN_BLESS").is_some() {
            fs::write(&expected, &made).unwrap();
        }

        assert!(read(&expected) == made, "{} differs; made:\n{made}", expected.display());
        cases += 1;
    }
    assert!(cases >= 2);
}

/// Formatting preserves the steps of each program. Inlining may depend on which calls share a line.
#[test]
fn formatting_preserves_the_steps() {
    if env::var("CARNELIAN_PLAIN").as_deref() != Ok("all") {
        let test = std::any::type_name_of_val(&formatting_preserves_the_steps);
        let status = Command::new(env::current_exe().unwrap())
            .args(["--exact", test.rsplit("::").next().unwrap()])
            .env("CARNELIAN_PLAIN", "all")
            .status()
            .unwrap();
        assert!(status.success());
        return;
    }

    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut found = Vec::new();
    ["examples", "tests", "src"].iter().for_each(|name| programs(&root.join(name), &mut found));

    let next = AtomicUsize::new(0);
    let compiled = AtomicUsize::new(0);
    let workers = thread::available_parallelism().map_or(1, |n| n.get().min(6));

    thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                while let Some(path) = found.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if check(path) {
                        compiled.fetch_add(1, Ordering::Relaxed);
                    }
                }
            });
        }
    });

    let compiled = compiled.into_inner();
    eprintln!("{} files, {compiled} compiled", found.len());
    assert!(found.len() > 150 && compiled > 100, "{} files, {compiled} compiled", found.len());
}

/// Checks the layout twice and compares both compilations where the original program compiled.
fn check(path: &Path) -> bool {
    let name = path.to_string_lossy().replace('\\', "/");
    let file = SourceFile::new(name.clone(), &fs::read_to_string(path).unwrap());
    let made = match format(&file) {
        Ok(made) => made,
        Err(NoLayout::Wrong(_)) => return false,
        Err(why) => panic!("{name}: {why:?}"),
    };

    let again = SourceFile::new(name.clone(), &made);
    assert_eq!(format(&again).unwrap(), made, "{name}");

    let Some(before) = rust(&file) else { return false };
    assert_eq!(rust(&again), Some(before), "{name}");
    true
}
