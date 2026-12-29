//! Multi-file corpus cases, including cross-file class inheritance and `eject`.

use std::fs;
use std::path::Path;
use std::process::Command;

/// Reads a file with Unix line endings.
fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap().replace("\r\n", "\n")
}

/// Runs a command in a test project and returns stdout.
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

/// Sets up a Cargo project copying `.crn` fixtures from `case` into `folder/src`.
fn setup_project(folder: &Path, case: &Path) {
    let src = folder.join("src");
    let _ = fs::remove_dir_all(&src);
    fs::create_dir_all(src.join("pets")).unwrap();

    let root = env!("CARGO_MANIFEST_DIR");
    let manifest = format!(
        "[package]\nname = \"cross_inherit\"\nversion = \"0.0.0\"\nedition = \"2021\"\n\n\
         [workspace]\n\n[build-dependencies]\ncarnelian = {{ path = {root:?} }}\n"
    );
    fs::write(folder.join("Cargo.toml"), manifest).unwrap();
    fs::write(folder.join("build.rs"), "fn main() {\n    carnelian::build(\"src\");\n}\n").unwrap();

    let include =
        |path: &str| format!("include!(concat!(env!(\"OUT_DIR\"), \"/{path}carnelian.rs\"));\n");
    let main = format!("pub mod pets;\n{}fn main() {{ app::main() }}\n", include(""));
    fs::write(src.join("main.rs"), main).unwrap();
    fs::write(src.join("pets/mod.rs"), include("pets/")).unwrap();

    for rel in ["animals.crn", "pets/dogs.crn", "pets/puppies.crn", "app.crn"] {
        fs::copy(case.join(rel), src.join(rel)).unwrap();
    }
}

#[test]
fn runtime_type_tests_recognize_subclasses_declared_downstream() {
    let case = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus/files/instances");
    let actual = output(&case, env!("CARGO_BIN_EXE_carnelian"), &["run", "main.crn"]);
    assert_eq!(actual, "False True True\nFalse True True\n");
}

#[test]
fn a_class_can_be_a_kind_of_one_in_another_file_and_survives_eject() {
    let case = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus/files/inherit");
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("cross_inherit");
    setup_project(&folder, &case);
    let expected = read(&case.join("expected.txt"));

    let cli = |args: &[&str]| output(&folder, env!("CARGO_BIN_EXE_carnelian"), args);
    let run = || output(&folder, env!("CARGO"), &["run", "--offline", "--quiet"]);
    assert_eq!(cli(&["check", "src/app.crn"]), "");
    assert_eq!(cli(&["run", "src/app.crn"]), expected);
    assert_eq!(run(), expected);

    cli(&["eject"]);
    assert!(!read(&folder.join("Cargo.toml")).contains("carnelian"));
    let src = folder.join("src");
    assert!(read(&src.join("animals.rs")).contains("pub trait AnyAnimal"));
    assert!(!read(&src.join("pets/dogs.rs")).contains("trait AnyAnimal"));
    assert!(
        read(&src.join("pets/dogs.rs")).contains("impl super::super::animals::AnyAnimal for Dog")
    );
    assert!(!read(&src.join("pets/puppies.rs")).contains("trait AnyAnimal"));
    assert!(read(&src.join("pets/puppies.rs"))
        .contains("impl super::super::animals::AnyAnimal for Puppy"));

    for rel in ["animals.crn", "pets/dogs.crn", "pets/puppies.crn", "app.crn"] {
        fs::remove_file(src.join(rel)).unwrap();
    }
    assert_eq!(run(), expected);
}
