//! The programs in `tests/corpus`: what they become, what that does, and what is refused.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs};

use carnelian::diagnostics::render;
use carnelian::source::SourceFile;
use carnelian::{compile, replacement, stubs, Crates};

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
const MANIFEST: &str = concat!(
    r#"
[package]
name = "made"
version = "0.0.0"
edition = "2021"

[workspace]

[dependencies]
"#,
    "carnelian-std = { path = '",
    env!("CARGO_MANIFEST_DIR"),
    "/src/carnelian-std', features = ['own'] }",
    r#"
regex = "1"

[profile.dev]
debug = false
"#
);

/// Builds programs, each a name and its Rust, as one project with this name. A warning is an error.
fn build(project: &str, all: &[(String, String)]) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(project);
    let programs = folder.join("src/bin");
    let _ = fs::remove_dir_all(&programs);
    fs::create_dir_all(&programs).unwrap();
    fs::write(folder.join("Cargo.toml"), MANIFEST).unwrap();

    for (name, rust) in all {
        fs::write(programs.join(format!("{name}.rs")), rust).unwrap();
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

/// What the program with this name prints. It ends well, or `stops`.
fn run(name: &str, folder: &Path, stops: bool) -> String {
    let binary = folder.join(format!("{name}{}", env::consts::EXE_SUFFIX));
    let ran = Command::new(binary).output().unwrap();

    let said = String::from_utf8(ran.stdout).unwrap();
    let why = String::from_utf8_lossy(&ran.stderr);
    assert_eq!(ran.status.success(), !stops, "{name}:\n{said}{why}");
    said.replace("\r\n", "\n")
}

/// The Rust that takes the place of a program for good.
fn alone(file: &SourceFile) -> String {
    let rust = replacement(file, &mut Crates::near(&file.name));
    let rust = rust.unwrap_or_else(|_| panic!("{}", mistakes(file)));
    assert_eq!(rust.text.lines().count(), rust.origins.len());
    assert!(!rust.text.replace(".crn::", "").contains(".crn"), "{}", rust.text);
    rust.text
}

/// A text without the lines of `.crn` files that its messages begin with.
fn without_lines(text: &str) -> String {
    let lines = text.lines().map(|line| match line.strip_prefix("main.crn:") {
        Some(rest) => rest.split_once(": ").unwrap().1,
        None => line,
    });
    lines.map(|line| format!("{line}\n")).collect()
}

#[test]
fn positional_collections_need_only_rust() {
    let source = "def added(*xs: int) -> int:\n    return sum(xs)\n";
    let rust = compile(&SourceFile::new("plain.crn", source)).unwrap();
    assert!(rust.text.contains("pub fn added(xs: &crn::Shared<Vec<i64>>) -> i64"));
    assert!(!rust.text.contains("carnelian_std"));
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
    let programs = cases.iter().map(|case| {
        let rust = compile(&program(case)).unwrap().text;
        (
            name(case).to_owned(),
            format!("pub mod made {{\n{rust}}}\n{}", read(&case.join("use.rs"))),
        )
    });
    let folder = build("made", &programs.collect::<Vec<_>>());

    for case in &cases {
        expect(&case.join("expected.txt"), &run(name(case), &folder, false));
    }
}

#[test]
fn rust_that_stands_alone_does_the_same() {
    let cases = cases("language");
    let mut programs = Vec::new();
    for case in &cases {
        let rust = alone(&program(case));
        let source = format!("pub mod made {{\n{rust}}}\n{}", read(&case.join("use.rs")));
        programs.push((name(case).to_owned(), source));
    }

    // The topics of the examples, which have many comments.
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/language");
    let topics = fs::read_dir(root).unwrap().map(|entry| entry.unwrap().path());
    let topics: Vec<PathBuf> = topics.filter(|topic| topic.join("expected.txt").exists()).collect();
    let stands_alone = |topic: &PathBuf| !["files", "python"].contains(&name(topic));
    let topics: Vec<PathBuf> = topics.into_iter().filter(stands_alone).collect();

    for topic in &topics {
        let text = read(&topic.join(format!("{}.crn", name(topic))));
        let rust = alone(&SourceFile::new("main.crn", &text));
        let main = "fn main() {\n    made::main()\n}\n";
        let source = format!("#[allow(dead_code)]\npub mod made {{\n{rust}}}\n{main}");
        programs.push((format!("topic_{}", name(topic)), source));
    }

    let folder = build("alone", &programs);
    for case in &cases {
        let wanted = without_lines(&read(&case.join("expected.txt")));
        assert_eq!(run(name(case), &folder, false), wanted, "{}", name(case));
    }
    for topic in &topics {
        let printed = run(&format!("topic_{}", name(topic)), &folder, name(topic) == "errors");
        assert_eq!(printed, read(&topic.join("expected.txt")), "{}", name(topic));
    }
}

#[test]
fn comments_stay_where_they_say_something() {
    for case in cases("ejected") {
        expect(&case.join("expected.rs"), &alone(&program(&case)));
    }
}

#[test]
fn a_wrong_program_is_refused_with_its_repairs() {
    for case in cases("rejected") {
        // Only `main.crn` is checked, so it would be refused for not finding another one.
        let all = fs::read_dir(&case).unwrap().map(|one| one.unwrap().path());
        let programs = all.filter(|path| path.extension().is_some_and(|end| end == "crn")).count();
        assert_eq!(programs, 1, "{} has another file, which nobody reads", case.display());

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

/// Runs a command in a test project and gives what it wrote.
fn output(folder: &Path, command: &str, args: &[&str]) -> String {
    let ran = Command::new(command)
        .args(args)
        .current_dir(folder)
        .env("CARGO_TARGET_DIR", folder.join("target"))
        .output()
        .unwrap();
    assert!(ran.status.success(), "{args:?}: {}", String::from_utf8_lossy(&ran.stderr));
    String::from_utf8(ran.stdout).unwrap().replace("\r\n", "\n")
}

#[test]
fn a_standard_type_is_shared_across_files_and_survives_eject() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("standard");
    let src = folder.join("src");
    let _ = fs::remove_dir_all(&src);
    fs::create_dir_all(src.join("std")).unwrap();

    let root = env!("CARGO_MANIFEST_DIR");
    let manifest = format!(
        "[package]\nname = \"standard\"\nversion = \"0.0.0\"\nedition = \"2021\"\n\n[workspace]\n\n\
         [build-dependencies]\ncarnelian = {{ path = {root:?} }}\n"
    );
    fs::write(folder.join("Cargo.toml"), manifest).unwrap();
    fs::write(folder.join("build.rs"), "fn main() {\n    carnelian::build(\"src\");\n}\n").unwrap();

    let include =
        |path: &str| format!("include!(concat!(env!(\"OUT_DIR\"), \"/{path}carnelian.rs\"));\n");
    let main = format!("pub mod std;\n{}fn main() {{\n    let id: app::IntOrStr = std::time::key();\n    assert_eq!(id, 3.into());\n    app::main()\n}}\n", include(""));
    fs::write(src.join("main.rs"), main).unwrap();
    fs::write(src.join("std/mod.rs"), include("std/")).unwrap();

    let local = "from std.time import Duration, milliseconds\n\n\
                 def current() -> Duration:\n    return milliseconds(4)\n\n\n\
                 def key() -> int | str:\n    return 3\n";
    let app = "from .std.time import current\nfrom std.encoding.url import percent_decode\n\
               from std.time import Duration\n\ntype Id = str | int\n\n\
               def twice(one: Duration) -> Duration:\n    return one + one\n\n\
               def main():\n    print(twice(current()), percent_decode(\"%2E\") or stop)\n";
    fs::write(src.join("std/time.crn"), local).unwrap();
    fs::write(src.join("app.crn"), app).unwrap();

    let cli = |args: &[&str]| output(&folder, env!("CARGO_BIN_EXE_carnelian"), args);
    let run = || output(&folder, env!("CARGO"), &["run", "--offline", "--quiet"]);
    assert_eq!(cli(&["check", "src/app.crn"]), "");
    assert_eq!(cli(&["run", "src/app.crn"]), "8ms .\n");
    assert_eq!(run(), "8ms .\n");

    cli(&["eject"]);
    assert!(!read(&folder.join("Cargo.toml")).contains("carnelian"));
    fs::remove_file(src.join("app.crn")).unwrap();
    fs::remove_file(src.join("std/time.crn")).unwrap();
    assert_eq!(run(), "8ms .\n");
}
