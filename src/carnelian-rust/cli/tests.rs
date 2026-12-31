use std::fs;
use std::path::PathBuf;

use super::nearby::{importers, note_nearby};
use super::run;
use crate::cargo::{Checked, Crates, Shared};
use crate::source::SourceFile;

/// The exit code, and what went to stdout and to stderr.
fn ran(args: &[&str]) -> (i32, String, String) {
    let args: Vec<String> = args.iter().map(|one| one.to_string()).collect();

    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run(&args, &mut out, &mut err).unwrap();

    (code, String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap())
}

/// An empty temporary folder for one CLI test.
fn temp_dir(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("carnelian-cli-{label}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn only_imports_of_the_right_file_count() {
    let root = temp_dir("importers");
    let target = root.join("one.crn");
    let child = root.join("pkg");
    fs::create_dir(&child).unwrap();
    fs::write(&target, "class Item:\n    id: int\n").unwrap();
    fs::write(root.join("text.crn"), "\"\"\"\nfrom .one import Item\n\"\"\"\n").unwrap();
    fs::write(root.join("other.crn"), "from .pkg.one import Item\n").unwrap();
    fs::write(child.join("one.crn"), "class Item:\n    code: int\n").unwrap();

    let factory = root.join("factory.crn");
    let reader = child.join("reader.crn");
    let report = child.join("report.crn");
    fs::write(&factory, "\u{feff}from .one import (\n    Item as Product,\n)\n").unwrap();
    fs::write(&reader, "from ..one import Item\r\n").unwrap();
    fs::write(&report, "from ..factory import make\nfrom std.csv import to_csv\n").unwrap();
    assert_eq!(importers(&target), [factory.clone()].into());

    let download = "from ..factory import make\nfrom std.http import download\n";
    fs::write(child.join("download.crn"), download).unwrap();
    fs::write(root.join("pyproject.toml"), "").unwrap();
    assert_eq!(importers(&target), [factory, reader, report].into());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_file_is_built_with_the_classes_below_those_that_it_only_uses() {
    let root = temp_dir("below");
    let feed = "from .animals import Animal\n\ndef feed(a: Animal) -> int:\n    return a.hp\n";
    fs::write(root.join("animals.crn"), "class Animal:\n    hp: int\n").unwrap();
    fs::write(root.join("feed.crn"), feed).unwrap();

    let target = root.join("feed.crn");
    let known = || {
        let file = SourceFile::new(target.to_string_lossy().replace('\\', "/"), feed);
        let (mut crates, mut shared) = (Crates::near(&file.name), Shared::default());
        let Ok(mut one) = Checked::read(&target, &file, &mut crates) else { panic!("it is wrong") };
        assert!(note_nearby(&mut one, &mut crates, &mut shared).is_empty());
        assert!(shared.lower_module(&mut one.program, &file, false).is_ok());
        one.program.parents.into_iter().collect::<Vec<_>>()
    };
    assert!(known().is_empty());

    let dogs = "from .animals import Animal\n\nclass Dog(Animal):\n    tricks: int\n";
    fs::write(root.join("dogs.crn"), dogs).unwrap();
    assert!(known().is_empty());

    let home = "from .dogs import Dog\nfrom .feed import feed\n\ndef main():\n    print(feed(Dog(1, 2)))\n";
    fs::write(root.join("home.crn"), home).unwrap();
    assert_eq!(known(), ["super::animals::Animal"]);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn version_goes_to_stdout() {
    let expected = format!("carnelian {}\n", crate::VERSION);
    assert_eq!(ran(&["--version"]), (0, expected, String::new()));
}

#[test]
fn an_unknown_command_fails_and_says_which() {
    let (code, out, err) = ran(&["biuld", "x"]);
    assert_eq!((code, out.as_str()), (2, ""));
    assert!(err.contains("`biuld x`"), "{err}");
}

#[test]
fn wasm_options_belong_to_wasm_only() {
    for args in [
        &["build", "x.crn", "--target", "wasm32-wasip1"][..],
        &["wasm", "x.crn", "--target"],
        &["wasm", "x.crn", "-o", "--release"],
        &["wasm", "x.crn", "y.crn"],
    ] {
        let (code, out, err) = ran(args);
        assert_eq!((code, out.as_str()), (2, ""));
        assert!(err.contains("usage: carnelian"), "{err}");
    }
}

#[test]
fn wasm_checks_local_modules_before_cargo() {
    let root = temp_dir("wasm-import");
    let file = root.join("main.crn");
    let work = "def plus(x: int) -> int:\n    return x + 1\n\n\ndef work():\n    together:\n        a = plus(1)\n        b = plus(2)\n    print(a, b)\n";
    fs::write(root.join("worker.crn"), work).unwrap();
    fs::write(&file, "from .worker import work\n\ndef main():\n    work()\n").unwrap();

    let (code, _, err) = ran(&["wasm", file.to_str().unwrap(), "--target", "wasm32-wasip1"]);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("worker.crn: synchronous `together` needs threads"), "{err}");
    assert!(!file.with_extension("wasm").exists());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn wasm_preserves_the_input_and_reports_unavailable_file_operations() {
    let root = temp_dir("wasm-files");
    let path = root.join("main.crn");
    let file = path.to_str().unwrap();
    let source = "def main():\n    print(42)\n";
    fs::write(&path, source).unwrap();
    let (code, _, err) = ran(&["wasm", file, "-o", file]);
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("is a source file"), "{err}");
    assert_eq!(fs::read_to_string(&path).unwrap(), source);

    fs::write(&path, "def main():\n    print(read_bytes(\"input\") or stop)\n").unwrap();
    let (code, _, err) = ran(&["wasm", file]);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("has no file system"), "{err}");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn wasm_rejects_a_non_wasm_target() {
    let (code, out, err) = ran(&["wasm", "missing.crn", "--target", "x86_64-unknown-linux-gnu"]);
    assert_eq!((code, out.as_str()), (2, ""));
    assert!(err.contains("is not a WebAssembly target"), "{err}");
}

#[test]
fn new_creates_program_library_and_python_projects() {
    let root = temp_dir("new-kinds");
    let app = root.join("my-shop");
    let lib = root.join("lib");
    let py = root.join("py-shop");

    let (code, out, err) = ran(&["new", app.to_str().unwrap()]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(out.contains("carnelian run src/my_shop.crn") && out.contains("cargo test"));
    assert!(app.join("Cargo.toml").exists() && app.join("src/my_shop.crn").exists());
    assert!(app.join("src/main.rs").exists() && app.join(".gitignore").exists());
    assert!(!app.join(".git").exists());

    let (code, out, err) = ran(&["new", "--lib", lib.to_str().unwrap()]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(out.contains("cargo test") && !out.contains("carnelian run"));
    assert!(lib.join("src/lib.rs").exists() && lib.join("src/core.crn").exists());

    let (code, out, err) = ran(&["new", py.to_str().unwrap(), "--python"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(out.contains("maturin develop") && py.join("pyproject.toml").exists());
    assert!(py.join("src/py_shop/__init__.py").exists() && py.join("src/py_shop/_rs.pyi").exists());
    assert!(
        py.join("src/py_shop/py.typed").exists()
            && py.join("src/py-shop-rust/py_shop.crn").exists()
    );

    // Every starter `.crn` file is already formatted cleanly.
    for file in [
        app.join("src/my_shop.crn"),
        lib.join("src/core.crn"),
        py.join("src/py-shop-rust/py_shop.crn"),
    ] {
        let (code, out, err) = ran(&["format", "--check", file.to_str().unwrap()]);
        assert_eq!((code, out.as_str(), err.as_str()), (0, "", ""));
    }
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn new_refuses_existing_folder_and_bad_names() {
    let root = temp_dir("new-refused");
    let existing = root.join("taken");
    fs::create_dir_all(&existing).unwrap();
    fs::write(existing.join("keep.txt"), "ok").unwrap();

    let (code, _, err) = ran(&["new", existing.to_str().unwrap()]);
    assert_eq!(code, 2);
    assert!(err.contains("already exists"), "{err}");
    assert_eq!(fs::read_to_string(existing.join("keep.txt")).unwrap(), "ok");

    for bad in ["123bad", "bad name", "match", "class", "con", "."] {
        let target =
            if bad == "." { bad.to_owned() } else { root.join(bad).to_string_lossy().into_owned() };
        let (code, _, err) = ran(&["new", &target]);
        assert_eq!(code, 2, "{bad}");
        assert!(!err.is_empty(), "{bad}");
    }
    let _ = fs::remove_dir_all(&root);
}
