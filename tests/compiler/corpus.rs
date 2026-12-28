//! The programs in `tests/corpus`: what they become, what that does, and what is refused.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs};

use carnelian::diagnostics::render;
use carnelian::source::SourceFile;
use carnelian::{compile, stubs};

/// The folders of the cases in a part of the corpus.
fn cases(part: &str) -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus").join(part);

    let mut found: Vec<PathBuf> = fs::read_dir(root)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_dir())
        .collect();
    found.sort();

    assert!(!found.is_empty(), "no case in {part}");
    found
}

/// The text of a file that has to be there.
fn read(path: &Path) -> String {
    fs::read_to_string(path)
        .unwrap_or_else(|why| panic!("{}: {why}", path.display()))
        .replace("\r\n", "\n")
}

/// The program of a case.
fn program(case: &Path) -> SourceFile {
    SourceFile::new("main.crn", &read(&case.join("main.crn")))
}

/// Everything that is wrong with a program, as the user sees it.
fn mistakes(file: &SourceFile) -> String {
    let found = compile(file).err().unwrap_or_default();
    let said: Vec<String> = found.iter().map(|one| render(one, file)).collect();
    said.join("\n")
}

/// Compares `made` with an expected file, or writes that file when `CARNELIAN_BLESS` is set.
fn expect(path: &Path, made: &str) {
    if env::var_os("CARNELIAN_BLESS").is_some() {
        fs::write(path, made).unwrap();
    }

    assert!(read(path) == made, "{} differs; made:\n{made}", path.display());
}

/// The manifest of the project that holds the programs of all cases.
const MANIFEST: &str = r#"
[package]
name = "made"
version = "0.0.0"
edition = "2021"

[workspace]

[dependencies]
indexmap = "2"
regex = "1"

[profile.dev]
debug = false
"#;

/// Builds `use.rs` around the Rust of each case, all in one project. A warning is an error.
fn build(cases: &[PathBuf]) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("made");
    let programs = folder.join("src/bin");
    let _ = fs::remove_dir_all(&programs);
    fs::create_dir_all(&programs).unwrap();
    fs::write(folder.join("Cargo.toml"), MANIFEST).unwrap();

    for case in cases {
        let rust = compile(&program(case)).unwrap().text;
        let source = format!("mod made {{\n{rust}}}\n{}", read(&case.join("use.rs")));
        fs::write(programs.join(format!("{}.rs", name(case))), source).unwrap();
    }

    let built = Command::new(env!("CARGO"))
        .args(["build", "--quiet", "--keep-going"])
        .env("RUSTFLAGS", "-Dwarnings")
        .env("CARGO_TARGET_DIR", folder.join("target"))
        .current_dir(&folder)
        .output()
        .unwrap();
    assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
    folder.join("target/debug")
}

/// The name of a case.
fn name(case: &Path) -> &str {
    case.file_name().unwrap().to_str().unwrap()
}

/// What the program of a case prints.
fn run(case: &Path, folder: &Path) -> String {
    let binary = folder.join(format!("{}{}", name(case), env::consts::EXE_SUFFIX));
    let ran = Command::new(binary).output().unwrap();

    let said = String::from_utf8(ran.stdout).unwrap();
    let why = String::from_utf8_lossy(&ran.stderr);
    assert!(ran.status.success(), "{}:\n{said}{why}", name(case));
    said.replace("\r\n", "\n")
}

#[test]
fn a_program_becomes_the_expected_rust() {
    for case in cases("language") {
        let file = program(&case);
        let rust =
            compile(&file).unwrap_or_else(|_| panic!("{}:\n{}", case.display(), mistakes(&file)));

        assert_eq!(rust.text.lines().count(), rust.origins.len(), "{}", case.display());
        expect(&case.join("expected.rs"), &rust.text);
    }
}

#[test]
fn the_rust_does_what_the_program_says() {
    let cases = cases("language");
    let folder = build(&cases);

    for case in &cases {
        expect(&case.join("expected.txt"), &run(case, &folder));
    }
}

#[test]
fn a_wrong_program_is_refused_with_its_repairs() {
    for case in cases("rejected") {
        let said = mistakes(&program(&case));

        assert!(!said.is_empty(), "{} was not refused", case.display());
        expect(&case.join("expected.txt"), &said);
    }
}

#[test]
fn what_python_may_use_has_the_expected_stub() {
    for case in cases("python") {
        let stub = stubs(&[program(&case)]);
        let stub = stub.unwrap_or_else(|_| panic!("{}", mistakes(&program(&case))));
        expect(&case.join("expected.pyi"), &stub);
    }
}
