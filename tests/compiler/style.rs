//! The rules of `CLAUDE.md` for how Rust is laid out here, as far as a test can see them.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The most lines a file may have.
const LONGEST_FILE: usize = 300;
/// The most lines the body of a function may have.
const LONGEST_FUNCTION: usize = 50;
/// The most lines that may stand together without a blank one.
const LONGEST_GROUP: usize = 12;

/// The most Rust files that may lie side by side in a folder.
const MOST_FILES: usize = 8;

/// Every Rust file below a folder.
fn files(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files(&path, found);
        } else if path.extension().is_some_and(|end| end == "rs") {
            found.push(path);
        }
    }
}

/// How deep a line stands.
fn depth(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// The first word of a line that declares something, without `pub` and the like.
fn declares(line: &str) -> Option<&str> {
    let line = line.trim_start().trim_start_matches("pub ").trim_start_matches("pub(crate) ");
    let word = line.split([' ', '<']).next()?;
    ["fn", "struct", "enum", "trait", "const", "type"].contains(&word).then_some(word)
}

/// Whether the declaration at `at` has a `///` above it, past its attributes.
fn is_described(lines: &[&str], at: usize) -> bool {
    let above = lines[..at].iter().rev().map(|line| line.trim_start());
    let mut above = above.skip_while(|line| line.starts_with("#[") || line.starts_with(")]"));
    above.next().is_some_and(|line| line.starts_with("///"))
}

/// The lines between the head of the function at `at`, which may have several, and its last brace.
fn body<'a>(lines: &'a [&'a str], at: usize) -> &'a [&'a str] {
    let deep = depth(lines[at]);
    let is_edge = |line: &&str| depth(line) == deep && !line.trim().is_empty();

    let start = lines[at..].iter().position(|line| is_edge(line) && line.ends_with('{'));
    let end = lines[at..].iter().position(|line| is_edge(line) && line.trim() == "}");
    match (start, end) {
        (Some(start), Some(end)) if start < end => &lines[at + start + 1..at + end],
        _ => &[],
    }
}

/// Everything in a file that breaks a rule.
fn broken(text: &str, is_test: bool) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    let mut found = Vec::new();

    if !is_test && !text.starts_with("//!") {
        found.push("1: the file does not say what it is for".to_owned());
    }
    if lines.len() > LONGEST_FILE {
        found.push(format!("{}: the file is too long", lines.len()));
    }

    let mut trait_impl = None;
    let mut in_text = false;
    for (at, line) in lines.iter().enumerate() {
        // Rust in a text is written, and does not belong to this file.
        if line.trim() == "\"\\" {
            in_text = true;
        } else if in_text {
            in_text = !line.contains("}\"");
            continue;
        }

        // What a trait describes is not described again.
        if trait_impl.is_some_and(|deep| depth(line) <= deep && !line.is_empty()) {
            trait_impl = None;
        }
        if line.trim_start().starts_with("impl") && line.contains(" for ") {
            trait_impl = Some(depth(line));
        }

        let Some(word) = declares(line) else { continue };
        let is_case = at > 0 && lines[at - 1].trim() == "#[test]";

        if trait_impl.is_none() && !is_case && !is_described(&lines, at) {
            found.push(format!("{}: this {word} is not described", at + 1));
        }
        if word == "fn" {
            let body = body(&lines, at);
            let group = body.split(|line| line.trim().is_empty()).map(<[_]>::len).max();

            if body.len() > LONGEST_FUNCTION {
                found.push(format!("{}: the function is too long", at + 1));
            }
            if group.unwrap_or(0) > LONGEST_GROUP {
                found.push(format!("{}: the function has no paragraphs", at + 1));
            }
        }
    }

    found
}

/// The folders that hold too many files side by side, whatever the size of these.
fn crowded(files: &[PathBuf]) -> Vec<String> {
    let mut counts: BTreeMap<&Path, usize> = BTreeMap::new();
    for file in files {
        *counts.entry(file.parent().unwrap()).or_default() += 1;
    }

    counts
        .into_iter()
        .filter(|(_, count)| *count > MOST_FILES)
        .map(|(folder, count)| format!("{}: {count} files side by side", folder.display()))
        .collect()
}

#[test]
fn a_crowded_folder_is_found() {
    let files = |folder: &str, count: usize| -> Vec<PathBuf> {
        (0..count).map(|at| Path::new(folder).join(format!("{at}.rs"))).collect()
    };

    assert_eq!(crowded(&files("a", 9)), ["a: 9 files side by side"]);
    assert!(crowded(&[files("a", 8), files("a/b", 8)].concat()).is_empty());
}

#[test]
fn the_rules_find_what_breaks_them() {
    let long = format!("//! x\n\n/// x\nfn f() {{\n{}}}\n", "    x();\n".repeat(13));
    assert_eq!(broken(&long, false), ["4: the function has no paragraphs"]);

    let bare =
        "use x;\n\nstruct A;\n\n/// x\n#[derive(X)]\npub enum B {}\n\nimpl A {\n    fn f() {}\n}\n";
    assert_eq!(
        broken(bare, false),
        [
            "1: the file does not say what it is for",
            "3: this struct is not described",
            "10: this fn is not described",
        ]
    );

    let free = "//! x\n\nimpl X for A {\n    fn f() {}\n}\n\n#[test]\nfn g() {}\n";
    assert!(broken(free, false).is_empty());
}

#[test]
fn every_file_keeps_the_rules() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut all = Vec::new();
    for folder in
        ["src/carnelian-rust", "src/carnelian-std", "src/carnelian-binding", "tests/compiler"]
    {
        files(&root.join(folder), &mut all);
    }

    let mut found = crowded(&all);
    for path in all {
        let is_test = path.ends_with("tests.rs");
        for one in broken(&fs::read_to_string(&path).unwrap(), is_test) {
            found.push(format!("{}:{one}", path.strip_prefix(root).unwrap().display()));
        }
    }

    assert!(found.is_empty(), "\n{}", found.join("\n"));
}

/// The files that git leaves out, among those that somebody may have written.
fn ignored() -> String {
    let folders = ["src", "docs", "examples", "tests/compiler", "tests/corpus", "tests/python"];
    let mut git = Command::new("git");
    git.args(["ls-files", "-z", "--others", "--ignored", "--exclude-standard"]);
    // Include every untracked Carnelian source beside the generated bindings.
    git.arg("--exclude=examples/other_languages/**/*.crn").arg("--").args(folders);

    let asked = git.current_dir(env!("CARGO_MANIFEST_DIR")).output().unwrap();
    assert!(asked.status.success(), "{}", String::from_utf8_lossy(&asked.stderr));
    String::from_utf8(asked.stdout).unwrap()
}

/// Files made by Python, the install and the builds in the other languages guide.
fn is_made(file: &str) -> bool {
    let Some(path) = file.strip_prefix("examples/other_languages/") else {
        return file.contains("__pycache__/") || file.contains("carnelian/_rs.");
    };
    if path.ends_with(".crn") {
        return false;
    }

    matches!(
        path,
        "shop.node"
            | "shop/Cargo.lock"
            | "native/Cargo.lock"
            | "ffi/Cargo.lock"
            | "wasm/Cargo.lock"
    ) || ["target/", "wasm/node/", "wasm/web/", "ffi/__pycache__/"]
        .iter()
        .any(|folder| path.starts_with(folder))
}

#[test]
fn a_clone_has_every_file() {
    let ignored = ignored();
    let lost: Vec<&str> = ignored.split_terminator('\0').filter(|file| !is_made(file)).collect();

    assert!(
        lost.is_empty(),
        "a clone would lack these:
{}",
        lost.join(
            "
"
        )
    );
}
