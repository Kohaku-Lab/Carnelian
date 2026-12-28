//! The programs in `tests/corpus`: what they become, what that does, and what is refused.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs, process};

use carnelian::compile;
use carnelian::diagnostics::render;
use carnelian::source::SourceFile;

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

/// Builds `use.rs` around the Rust of a case and gives what it prints. A warning is an error.
fn run(case: &Path, folder: &Path) -> String {
    let name = case.file_name().unwrap().to_str().unwrap();
    let source = folder.join(format!("{name}.rs"));
    let binary = folder.join(format!("{name}.exe"));

    let rust = compile(&program(case)).unwrap().text;
    fs::write(&source, format!("mod made {{\n{rust}}}\n{}", read(&case.join("use.rs")))).unwrap();

    let built = Command::new(env::var("RUSTC").unwrap_or("rustc".to_owned()))
        .args(["--edition=2021", "-Dwarnings", "-Cdebuginfo=0", "-o"])
        .args([&binary, &source])
        .output()
        .unwrap();
    assert!(built.status.success(), "{name}:\n{}", String::from_utf8_lossy(&built.stderr));

    let ran = Command::new(&binary).output().unwrap();
    let said = String::from_utf8(ran.stdout).unwrap();
    assert!(ran.status.success(), "{name}:\n{said}{}", String::from_utf8_lossy(&ran.stderr));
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
    let folder = env::temp_dir().join(format!("carnelian-corpus-{}", process::id()));
    fs::create_dir_all(&folder).unwrap();

    for case in cases("language") {
        let said = run(&case, &folder);
        expect(&case.join("expected.txt"), &said);
    }

    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_wrong_program_is_refused_with_its_repairs() {
    for case in cases("rejected") {
        let said = mistakes(&program(&case));

        assert!(!said.is_empty(), "{} was not refused", case.display());
        expect(&case.join("expected.txt"), &said);
    }
}
